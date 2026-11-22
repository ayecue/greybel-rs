import type { FieldTagContainer } from './field-tag-container.js';
import type { MemberTagContainer } from './member-tag-container.js';
import type { Tag } from './tag.js';

/** The type of a field's value, with the struct, union or enumeration it is declared as. */
export type ValueType =
  | { readonly kind: 'bool' | 'char' | 'string' | 'bytes' | 'number' }
  | { readonly kind: 'struct'; readonly of: () => StructMetadata }
  | { readonly kind: 'union'; readonly of: () => TypeMetadata }
  | { readonly kind: 'enumeration'; readonly of: () => EnumerationMetadata }
  | { readonly kind: 'list'; readonly item: ValueType }
  | { readonly kind: 'record'; readonly key: ValueType; readonly value: ValueType }
  | { readonly kind: 'nullable'; readonly value: ValueType };

/** The metadata of a declared type: its doc comment and its tags. */
export interface TypeMetadata {
  readonly docs?: string;
  readonly tags: readonly Tag[];
}

/** The metadata of a generated struct class: its own, and that of its fields. */
export interface StructMetadata extends TypeMetadata {
  readonly fields: readonly FieldTagContainer[];
}

/** The metadata of a generated enumeration's namespace: its own, and that of its members. */
export interface EnumerationMetadata extends TypeMetadata {
  readonly members: readonly MemberTagContainer[];
}
