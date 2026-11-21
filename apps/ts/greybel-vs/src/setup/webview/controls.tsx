import type { ComponentChildren } from 'preact';

/** A codicon, as VS Code draws its icons. */
export function Icon({ name, isSpinning = false }: { name: string; isSpinning?: boolean }) {
  return <i class={`codicon codicon-${name}${isSpinning ? ' codicon-modifier-spin' : ''}`} aria-hidden="true" />;
}

/** An icon button, as in VS Code's view and list toolbars; `label` is its tooltip and accessible name. */
export function IconButton({
  icon,
  label,
  isDisabled = false,
  isSpinning = false,
  onClick
}: {
  icon: string;
  label: string;
  isDisabled?: boolean;
  isSpinning?: boolean;
  onClick: () => void;
}) {
  return (
    <button class="icon-button" title={label} aria-label={label} disabled={isDisabled} onClick={onClick}>
      <Icon name={icon} isSpinning={isSpinning} />
    </button>
  );
}

/**
 * A section with a header like a VS Code view pane: its title and `actions` icon buttons. With `onToggle`, the
 * header collapses and expands it.
 */
export function Pane({
  title,
  actions,
  isCollapsed = false,
  onToggle,
  children
}: {
  title: string;
  actions?: ComponentChildren;
  isCollapsed?: boolean;
  onToggle?: () => void;
  children: ComponentChildren;
}) {
  return (
    <section class={isCollapsed ? 'pane collapsed' : 'pane'} aria-label={title}>
      <header class="pane-header">
        {onToggle === undefined ? (
          <h2 class="pane-title">{title}</h2>
        ) : (
          <button class="pane-toggle" aria-expanded={!isCollapsed} onClick={onToggle}>
            <Icon name={isCollapsed ? 'chevron-right' : 'chevron-down'} />
            <h2 class="pane-title">{title}</h2>
          </button>
        )}
        {actions === undefined || isCollapsed ? null : <div class="pane-actions">{actions}</div>}
      </header>
      {isCollapsed ? null : <div class="pane-body">{children}</div>}
    </section>
  );
}

/** Radio option; `children` follow its label in a column aligned across options. */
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
