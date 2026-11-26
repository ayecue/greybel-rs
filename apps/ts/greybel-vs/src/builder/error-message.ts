import { ChannelError } from 'duplex-core';
import { BuildFailure } from 'greybel-builder';
import vscode from 'vscode';

import { JobReplacement } from '../jobs/job';
import { ErrorReporter } from '../runtime/error-message';
import { GameSetupOffer } from '../setup/offer';

export class BuildFailureReporter {
  static readonly JOB_GROUP = 'build';

  readonly #errorReporter = new ErrorReporter();

  describe(error: unknown): string {
    const failure = error instanceof ChannelError ? error.failure : undefined;

    if (failure instanceof BuildFailure.Invalid) {
      return failure.location
        ? `${failure.message} at ${this.#errorReporter.describeLocation(failure.location)}`
        : failure.message;
    }

    if (failure instanceof BuildFailure.Unreachable) return failure.message;
    if (failure instanceof BuildFailure.Unavailable) return 'Grey Hack import is not available here.';

    return error instanceof Error ? error.message : String(error);
  }

  show(error: unknown): void {
    if (error instanceof JobReplacement) return;

    if (error instanceof vscode.CancellationError) {
      vscode.window.showInformationMessage(
        'Stopped the import into Grey Hack. Files the game created before stay in the game.'
      );

      return;
    }

    const failure = error instanceof ChannelError ? error.failure : undefined;

    if (failure instanceof BuildFailure.Invalid) {
      this.#errorReporter.show(failure.message, failure.location ?? undefined);
    } else if (failure instanceof BuildFailure.Unreachable) {
      void GameSetupOffer.show(failure.message);
    } else if (failure instanceof BuildFailure.Unavailable) {
      vscode.window.showErrorMessage('Grey Hack import is not available here.');
    } else {
      vscode.window.showErrorMessage(error instanceof Error ? error.message : String(error));
    }
  }
}
