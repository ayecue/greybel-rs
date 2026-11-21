/** The props that let a `Pane` collapse and expand. */
export interface PaneToggle {
  readonly isCollapsed: boolean;
  readonly onToggle: () => void;
}
