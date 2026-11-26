import type { ComponentChildren } from 'preact';

export function Icon({ name, hasSpinAnimation = false }: { name: string; hasSpinAnimation?: boolean }) {
  return <i class={`codicon codicon-${name}${hasSpinAnimation ? ' codicon-modifier-spin' : ''}`} aria-hidden="true" />;
}

export function IconButton({
  icon,
  label,
  isInactive = false,
  hasSpinAnimation = false,
  onClick
}: {
  icon: string;
  label: string;
  isInactive?: boolean;
  hasSpinAnimation?: boolean;
  onClick: () => void;
}) {
  return (
    <button class="icon-button" title={label} aria-label={label} disabled={isInactive} onClick={onClick}>
      <Icon name={icon} hasSpinAnimation={hasSpinAnimation} />
    </button>
  );
}

export function Pane({
  title,
  actions,
  hasCollapsedBody = false,
  onToggle,
  children
}: {
  title: string;
  actions?: ComponentChildren;
  hasCollapsedBody?: boolean;
  onToggle?: () => void;
  children: ComponentChildren;
}) {
  return (
    <section class={hasCollapsedBody ? 'pane collapsed' : 'pane'} aria-label={title}>
      <header class="pane-header">
        {onToggle === undefined ? (
          <h2 class="pane-title">{title}</h2>
        ) : (
          <button class="pane-toggle" aria-expanded={!hasCollapsedBody} onClick={onToggle}>
            <Icon name={hasCollapsedBody ? 'chevron-right' : 'chevron-down'} />
            <h2 class="pane-title">{title}</h2>
          </button>
        )}
        {actions === undefined || hasCollapsedBody ? null : <div class="pane-actions">{actions}</div>}
      </header>
      {hasCollapsedBody ? null : <div class="pane-body">{children}</div>}
    </section>
  );
}

export function Option({
  group,
  label,
  isCurrentChoice,
  isInactive,
  onSelect,
  children
}: {
  group: string;
  label: string;
  isCurrentChoice: boolean;
  isInactive: boolean;
  onSelect: () => void;
  children?: ComponentChildren;
}) {
  return (
    <div class="option">
      <label>
        <input type="radio" name={group} checked={isCurrentChoice} disabled={isInactive} onChange={onSelect} />
        {label}
      </label>
      {children}
    </div>
  );
}

export function Note({ children }: { children: ComponentChildren }) {
  return <p class="note indented">{children}</p>;
}

export function PathLabel({ path }: { path: string }) {
  return (
    <span class="path" title={path}>
      {path}
    </span>
  );
}
