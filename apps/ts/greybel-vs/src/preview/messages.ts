export interface SourceDescription {
  readonly id: number;
  readonly label: string;
  readonly isActive: boolean;
}

export type PreviewEvent =
  | {
      readonly type: 'sources';
      readonly sources: readonly SourceDescription[];
      readonly currentSourceId: number | null;
    }
  /** `null` splits long lines as the game does. */
  | { readonly type: 'lineLimits'; readonly lineLimits: { textPerLine: number; tagsPerLine?: number } | null };

export type PreviewRequest = { readonly type: 'selectSource'; readonly id: number };
