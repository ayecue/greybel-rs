import type { Tag } from './tag.js';

export interface MemberTagContainer {
  readonly name: string;
  readonly value: number;
  readonly docs?: string;
  readonly tags: readonly Tag[];
}
