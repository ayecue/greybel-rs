import type { ComponentChildren } from 'preact';

import { Icon } from '../../setup/webview/controls';

/**
 * A row like a VS Code tree item: an icon, a label, a dimmed description, and `actions` icon buttons shown on hover
 * and focus. `details` go on lines under it; with `onClick` the row is a button.
 */
export function ListRow({
  icon,
  iconClass,
  isSpinning = false,
  label,
  description,
  title,
  actions,
  details,
  onClick
}: {
  icon: string;
  iconClass?: string;
  isSpinning?: boolean;
  label: string;
  description?: string;
  title?: string;
  actions?: ComponentChildren;
  details?: ComponentChildren;
  onClick?: () => void;
}) {
  const content = (
    <>
      <span class={iconClass === undefined ? 'row-icon' : `row-icon ${iconClass}`}>
        <Icon name={icon} isSpinning={isSpinning} />
      </span>
      <span class="row-label">{label}</span>
      {description === undefined ? null : <span class="row-description">{description}</span>}
    </>
  );

  return (
    <li class="row" title={title}>
      <div class="row-line">
        {onClick === undefined ? (
          <div class="row-content">{content}</div>
        ) : (
          <button class="row-content" onClick={onClick}>
            {content}
          </button>
        )}
        {actions === undefined ? null : <span class="row-actions">{actions}</span>}
      </div>
      {details}
    </li>
  );
}
