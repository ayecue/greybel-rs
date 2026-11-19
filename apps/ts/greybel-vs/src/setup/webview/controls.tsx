import type { ComponentChildren } from 'preact';

/** A titled section; `controls` are aligned right of the title. */
export function Card({
  title,
  controls,
  children
}: {
  title: string;
  controls?: ComponentChildren;
  children: ComponentChildren;
}) {
  return (
    <section class="card" aria-label={title}>
      <header>
        <h2>{title}</h2>
        {controls === undefined ? null : <div class="controls">{controls}</div>}
      </header>
      {children}
    </section>
  );
}

/** A radio option of `group`; `controls` follow it in a column so they line up. */
export function Option({
  group,
  label,
  isSelected,
  isDisabled,
  onSelect,
  children
}: {
  group: string;
  label: string;
  isSelected: boolean;
  isDisabled: boolean;
  onSelect: () => void;
  children?: ComponentChildren;
}) {
  return (
    <div class="option">
      <label>
        <input type="radio" name={group} checked={isSelected} disabled={isDisabled} onChange={onSelect} />
        {label}
      </label>
      {children}
    </div>
  );
}

/** A note under an option, indented to its text. */
export function Note({ children }: { children: ComponentChildren }) {
  return <p class="note indented">{children}</p>;
}

/** A path on one line, shortened where it doesn't fit; the complete path shows on hover. */
export function PathLabel({ path }: { path: string }) {
  return (
    <span class="path" title={path}>
      {path}
    </span>
  );
}
