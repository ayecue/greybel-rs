import type { Completion, CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import { json } from '@codemirror/lang-json';
import { ensureSyntaxTree, syntaxTree } from '@codemirror/language';
import { setDiagnostics, type Diagnostic } from '@codemirror/lint';
import type { EditorState, Extension, TransactionSpec } from '@codemirror/state';
import { hoverTooltip, type Tooltip } from '@codemirror/view';
import type { SyntaxNode, Tree } from '@lezer/common';
import { JsonEnumerationCodec } from 'typecast-json';
import type {
  EnumerationMetadata,
  FieldTagContainer,
  MemberTagContainer,
  StructMetadata,
  ValueType
} from 'typedef-core';

import type { ManifestProblem } from '../project/manifest-problem.js';

const PARSE_TIMEOUT = 200;

/** A setting at a place: its value type, and the field naming it, when there is one. */
interface Setting {
  readonly type: ValueType;
  readonly field?: FieldTagContainer;
}

/** `*` in `path` stands for a list item. */
interface Place {
  readonly path: readonly string[];
  readonly kind: 'name' | 'value';
  readonly node: SyntaxNode | undefined;
  readonly names: readonly string[];
}

type Json = null | boolean | number | string | readonly Json[] | { readonly [key: string]: Json };

/**
 * JSON language, completion and hovers for `greybel.json`, from the field metadata of its root struct and the JSON of
 * its defaults.
 */
export class ManifestHelp {
  readonly #root: StructMetadata;
  readonly #defaults: Json;

  constructor(root: StructMetadata, defaults: Json) {
    this.#root = root;
    this.#defaults = defaults;
  }

  extension(): Extension {
    return [
      json(),
      json().language.data.of({ autocomplete: (context: CompletionContext) => this.#complete(context) }),
      hoverTooltip((view, pos) => this.#createHover(view.state, pos))
    ];
  }

  createProblemUpdate(state: EditorState, problem: ManifestProblem | undefined): TransactionSpec {
    const diagnostics: Diagnostic[] = [];

    if (problem !== undefined) {
      const line = state.doc.line(Math.min(Math.max(problem.line, 1), state.doc.lines));
      const indentation = /^\s*/.exec(line.text)?.[0].length ?? 0;

      diagnostics.push({ from: line.from + indentation, to: line.to, severity: 'error', message: problem.message });
    }

    return setDiagnostics(state, diagnostics);
  }

  #complete(context: CompletionContext): CompletionResult | null {
    const place = this.#findPlace(context.state, context.pos);

    if (place === undefined) return null;

    const setting = this.#findSetting(place.path);

    if (setting === undefined) return null;

    const inString = place.node?.name === 'String' || place.node?.name === 'PropertyName';
    const from = inString ? place.node!.from : context.pos;
    const to = inString ? place.node!.to : context.pos;

    if (!inString && !context.explicit && place.kind === 'name') {
      const before = context.state.sliceDoc(Math.max(0, context.pos - 1), context.pos);

      if (!/[{,\s]/.test(before)) return null;
    }

    const options =
      place.kind === 'name'
        ? this.#getNameCompletions(setting.type, place, inString)
        : this.#getValueCompletions(setting.type);

    return options.length === 0 ? null : { from, to, options, filter: true };
  }

  #getNameCompletions(type: ValueType, place: Place, inString: boolean): Completion[] {
    const apply = (name: string) => (inString ? JSON.stringify(name) : `${JSON.stringify(name)}: `);

    if (type.kind === 'record') {
      return this.#getMemberTexts(this.#findEnumeration(type.key))
        .filter(([text]) => !place.names.includes(text))
        .map(([text, member]) => ({ label: text, type: 'property', info: member.docs, apply: apply(text) }));
    }

    return this.#getFields(type)
      .filter((field) => !place.names.includes(field.property))
      .map((field) => ({
        label: field.property,
        type: 'property',
        detail: this.#describeType(field.type),
        info: this.#getDescription(field),
        apply: apply(field.property)
      }));
  }

  #getValueCompletions(type: ValueType): Completion[] {
    const completions: Completion[] = this.#getMemberTexts(this.#findEnumeration(type)).map(([text, member]) => ({
      label: JSON.stringify(text),
      type: 'enum',
      info: member.docs
    }));

    if (this.#unwrapNullable(type).kind === 'bool') {
      completions.push({ label: 'true', type: 'keyword', info: undefined });
      completions.push({ label: 'false', type: 'keyword', info: undefined });
    }

    return completions;
  }

  #createHover(state: EditorState, pos: number): Tooltip | null {
    const node = this.#parseTree(state, pos).resolveInner(pos, 1);
    const target = node.name === 'PropertyName' || node.name === 'String' ? node : undefined;

    if (target === undefined) return null;

    const place = this.#findPlace(state, target.from + 1);

    if (place === undefined) return null;

    const text = JSON.parse(state.sliceDoc(target.from, target.to)) as string;
    const lines = place.kind === 'name' ? this.#describeName(place.path, text) : this.#describeValue(place.path, text);

    if (lines === undefined) return null;

    return {
      pos: target.from,
      end: target.to,
      above: true,
      create: () => {
        const dom = document.createElement('div');

        dom.className = 'cm-manifest-hover';
        for (const [index, line] of lines.entries()) {
          const element = document.createElement(index === 0 ? 'code' : 'p');

          element.textContent = line;
          dom.append(element);
        }

        return { dom };
      }
    };
  }

  #describeName(path: readonly string[], name: string): string[] | undefined {
    const setting = this.#findSetting([...path, name]);

    if (setting === undefined) return undefined;

    const parent = this.#findSetting(path)?.type;
    const lines = [`${name}: ${this.#describeType(setting.type)}`];
    const description =
      setting.field === undefined
        ? this.#findMember(parent?.kind === 'record' ? parent.key : undefined, name)?.docs
        : this.#getDescription(setting.field);

    const fallback = this.#findDefault([...path, name]);

    if (description !== undefined) lines.push(description);
    if (fallback !== undefined) lines.push(`Default: ${JSON.stringify(fallback)}`);

    return lines;
  }

  #describeValue(path: readonly string[], text: string): string[] | undefined {
    const member = this.#findMember(this.#findSetting(path)?.type, text);

    if (member?.docs === undefined) return undefined;

    return [JSON.stringify(text), member.docs.replaceAll('\n', ' ')];
  }

  /**
   * The syntax tree up to `pos`. The editor parses in time slices, so on a busy machine its tree can end before `pos`;
   * completions and hovers then parse the remainder for up to `PARSE_TIMEOUT`.
   */
  #parseTree(state: EditorState, pos: number): Tree {
    return ensureSyntaxTree(state, pos, PARSE_TIMEOUT) ?? syntaxTree(state);
  }

  /** Undefined outside the top-level object. */
  #findPlace(state: EditorState, pos: number): Place | undefined {
    const inner = this.#parseTree(state, pos).resolveInner(pos, -1);

    if ((inner.name === '}' || inner.name === ']') && pos >= inner.to) return undefined;

    const path: string[] = [];
    let kind: Place['kind'] | undefined;
    let object: SyntaxNode | undefined;

    for (let child: SyntaxNode | null = inner; child !== null; child = child.parent) {
      const parent = child.parent;

      if (kind === undefined && child.name === 'Property') {
        const colon = child.getChild(':');

        if (colon !== null && pos >= colon.to) {
          kind = 'value';
          path.unshift(this.#getPropertyName(state, child));
        }
      } else if (kind === undefined) {
        if (child.name === 'PropertyName' || child.name === 'Object') kind = 'name';
        else if (child.name === 'Array' || (parent?.name === 'Property' && child.name !== 'PropertyName')) {
          kind = 'value';
        }
      }

      if (kind === 'name' && object === undefined && child.name === 'Object') object = child;
      if (parent?.name === 'Property' && child.name !== 'PropertyName') {
        path.unshift(this.#getPropertyName(state, parent));
      } else if (parent?.name === 'Array') {
        path.unshift('*');
      }
    }

    if (kind === undefined || (kind === 'name' && object === undefined)) return undefined;

    const own = inner.name === 'PropertyName' ? this.#getText(state, inner) : undefined;
    const names = (object?.getChildren('Property') ?? [])
      .map((property) => this.#getPropertyName(state, property))
      .filter((name) => name !== own);
    const isValue = ['String', 'PropertyName', 'Number', 'True', 'False', 'Null'].includes(inner.name);

    return { path, kind, node: isValue ? inner : undefined, names };
  }

  #getPropertyName(state: EditorState, property: SyntaxNode): string {
    const name = property.getChild('PropertyName');

    return name === null ? '' : this.#getText(state, name);
  }

  #getText(state: EditorState, node: SyntaxNode): string {
    return state.sliceDoc(node.from, node.to).replace(/^"|"$/g, '');
  }

  /** The setting at `path`: a field of a struct, an entry of a record or an item of a list. */
  #findSetting(path: readonly string[]): Setting | undefined {
    let setting: Setting | undefined = { type: { kind: 'struct', of: () => this.#root } };

    for (const name of path) {
      if (setting === undefined) return undefined;

      const type = this.#unwrapNullable(setting.type);

      if (type.kind === 'list' && name === '*') setting = { type: type.item };
      else if (type.kind === 'record') setting = { type: type.value };
      else {
        const field = this.#getFields(type).find((candidate) => candidate.property === name);

        setting = field === undefined ? undefined : { type: field.type, field };
      }
    }

    return setting;
  }

  /** The default at `path`; undefined for an item of a list or an entry of a record. */
  #findDefault(path: readonly string[]): Json | undefined {
    let value: Json | undefined = this.#defaults;

    for (const name of path) {
      value =
        typeof value === 'object' && value !== null && !Array.isArray(value)
          ? (value as Record<string, Json>)[name]
          : undefined;
    }

    return value;
  }

  #unwrapNullable(type: ValueType): ValueType {
    return type.kind === 'nullable' ? this.#unwrapNullable(type.value) : type;
  }

  #getFields(type: ValueType): readonly FieldTagContainer[] {
    const struct = this.#unwrapNullable(type);

    return struct.kind === 'struct' ? struct.of().fields : [];
  }

  #findEnumeration(type: ValueType | undefined): EnumerationMetadata | undefined {
    const enumeration = type === undefined ? undefined : this.#unwrapNullable(type);

    return enumeration?.kind === 'enumeration' ? enumeration.of() : undefined;
  }

  /** The members of `enumeration` with the strings `greybel.json` writes them as. */
  #getMemberTexts(enumeration: EnumerationMetadata | undefined): [string, MemberTagContainer][] {
    if (enumeration === undefined) return [];

    return enumeration.members.map((member) => [JsonEnumerationCodec.getMemberText(enumeration, member), member]);
  }

  #findMember(type: ValueType | undefined, text: string): MemberTagContainer | undefined {
    return this.#getMemberTexts(this.#findEnumeration(type)).find(([other]) => other === text)?.[1];
  }

  #describeType(type: ValueType): string {
    switch (type.kind) {
      case 'nullable':
        return `${this.#describeType(type.value)} | null`;
      case 'bool':
        return 'boolean';
      case 'enumeration':
        return this.#getMemberTexts(type.of())
          .map(([text]) => JSON.stringify(text))
          .join(' | ');
      case 'list':
        return `${this.#describeType(type.item)}[]`;
      case 'record':
      case 'struct':
      case 'union':
        return 'object';
      default:
        return type.kind;
    }
  }

  /** The field's doc comment, or else that of its struct or enumeration. */
  #getDescription(field: FieldTagContainer): string | undefined {
    const type = this.#unwrapNullable(field.type);
    const typeDocs = type.kind === 'struct' || type.kind === 'enumeration' ? type.of().docs : undefined;

    return (field.docs ?? typeDocs)?.replaceAll('\n', ' ');
  }
}
