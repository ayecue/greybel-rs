/** A source the preview can show: a run or debug session. */
export interface SourceDescription {
  readonly id: number;
  readonly label: string;
  readonly isRunning: boolean;
}

/** A message of the extension to the preview page, beside its terminal channel. */
export type PreviewEvent =
  | { readonly type: 'sources'; readonly sources: readonly SourceDescription[]; readonly current: number | null }
  /** `null` splits long lines as the game does. */
  | { readonly type: 'lineLimits'; readonly lineLimits: { textPerLine: number; tagsPerLine?: number } | null };

/** A message of the preview page to the extension, beside its terminal channel. */
export type PreviewRequest = { readonly type: 'selectSource'; readonly id: number };
