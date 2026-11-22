import { ErrorCode } from '../../definition.generated.js';
import { CORE, type VersionNumber } from '../../protocol/index.js';

/** How the provider's version differs from the client's requirement. */
export enum VersionConflict {
  /** The provider is older than the client requires. */
  OlderProvider = 'olderProvider',
  /** The provider is newer than the client requires, or no longer supports the client's version. */
  NewerProvider = 'newerProvider',
  /** The provider accepts the client's version, but their definitions of it differ, as for unreleased builds. */
  DefinitionDifference = 'definitionDifference'
}

/** The version a refusal is about: the channel's protocol, or duplex's core, which every protocol's frames use. */
export enum VersionSubject {
  Protocol = 'protocol',
  Core = 'core'
}

/**
 * What a provider's refusal of a client's version says: the provider's version, the version the client requires, and
 * which side has to be updated.
 */
export class VersionRefusal {
  private constructor(
    /** The provider's version: of its protocol, or of duplex's core when the cores don't match. */
    readonly provider: VersionNumber,
    /** The client's version, whose major version the provider has to accept. */
    readonly client: VersionNumber,
    /** The major versions the provider accepts, its own and those it migrates. */
    readonly providerMajors: readonly number[],
    readonly subject: VersionSubject,
    readonly conflict: VersionConflict
  ) {}

  /**
   * The refusal of a `Refuse` frame with `reason`, which a provider at protocol `provider` and core `providerCore`
   * sent to a client at protocol `client`; none for reasons that aren't about versions.
   */
  static create(
    reason: ErrorCode,
    providerCore: VersionNumber,
    provider: VersionNumber,
    providerMajors: readonly number[],
    client: VersionNumber
  ): VersionRefusal | undefined {
    if (reason !== ErrorCode.VersionMismatch && reason !== ErrorCode.UnsupportedVersion) return undefined;

    const isCore = providerCore.major !== CORE.major;
    const subject = isCore ? VersionSubject.Core : VersionSubject.Protocol;
    const providerVersion = isCore ? providerCore : provider;
    const clientVersion = isCore ? CORE : client;
    const isAccepted =
      providerVersion.major === clientVersion.major || (!isCore && providerMajors.includes(clientVersion.major));
    let conflict: VersionConflict;

    if (reason === ErrorCode.UnsupportedVersion) conflict = VersionConflict.NewerProvider;
    else if (isAccepted) conflict = VersionConflict.DefinitionDifference;
    else if (providerVersion.major < clientVersion.major) conflict = VersionConflict.OlderProvider;
    else conflict = VersionConflict.NewerProvider;

    return new VersionRefusal(providerVersion, clientVersion, [...providerMajors], subject, conflict);
  }

  /** Whether the provider has to be updated, rather than the client. */
  get isProviderUpdate(): boolean {
    return this.conflict === VersionConflict.OlderProvider;
  }

  toString(): string {
    const { provider, client } = this;
    const core = this.subject === VersionSubject.Core ? "'s duplex core" : '';
    const providerVersion = `${provider.major}.${provider.minor}`;

    if (this.conflict === VersionConflict.DefinitionDifference) {
      const clientVersion = `${client.major}.${client.minor}`;

      return clientVersion === providerVersion
        ? `The provider${core} and the client are both at version ${providerVersion} but their definitions differ; rebuild one of them.`
        : `The provider${core} at version ${providerVersion} accepts the client's version ${clientVersion} but their definitions of it differ; rebuild one of them.`;
    }

    const requirement = provider.major === client.major ? `${client.major}.${client.minor}` : `${client.major}.x`;

    return `The provider${core} is at version ${providerVersion} which does not satisfy the client requirement of ${requirement}. Please update the ${this.isProviderUpdate ? 'provider' : 'client'}.`;
  }
}
