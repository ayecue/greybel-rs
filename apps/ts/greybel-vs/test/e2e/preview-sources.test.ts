import * as assert from 'assert';
import { Output } from 'greybel-io-web';

import { PreviewSourceList } from '../../src/preview/source-list';

function print(text: string): Output {
  return new Output.Print({ text, newLine: true, replace: false });
}

function createList(): PreviewSourceList {
  return new PreviewSourceList({ handleEntries: () => {}, handleChange: () => {} });
}

describe('the output preview sources', () => {
  it('should show the newest source and number a second one of a running name', () => {
    const list = createList();

    const first = list.create('main.src', undefined);
    const second = list.create('main.src', undefined);

    assert.deepStrictEqual(
      list.sources.map((source) => source.label),
      ['main.src', 'main.src #2']
    );
    assert.strictEqual(list.currentSource, second);

    first.end();
    second.end();

    assert.strictEqual(list.create('main.src', undefined).label, 'main.src');
  });

  it('should store the output of a source from its last clear on', () => {
    const list = createList();

    const source = list.create('main.src', undefined);

    source.show([print('a'), print('b')]);
    source.show([new Output.Clear(), print('c')]);

    assert.deepStrictEqual(
      source.entries.map((entry) => (entry instanceof Output.Print ? entry.text : 'clear')),
      ['clear', 'c']
    );

    const readOnlySource = createList().restore(42, source.store());

    assert.strictEqual(readOnlySource.isActive, false);
    assert.deepStrictEqual(
      readOnlySource.entries.map((entry) => (entry instanceof Output.Print ? entry.text : 'clear')),
      ['c']
    );
  });

  it('should drop the oldest ended sources past the most it stores', () => {
    const list = createList();

    const activeSource = list.create('server.src', undefined);

    for (let index = 0; index < PreviewSourceList.MAX_SOURCES + 3; index++) {
      list.create(`job${index}.src`, undefined).end();
    }

    assert.strictEqual(list.sources.length, PreviewSourceList.MAX_SOURCES);
    assert.ok(list.sources.includes(activeSource), 'a running source stays');
    assert.strictEqual(list.sources.at(-1)?.label, `job${PreviewSourceList.MAX_SOURCES + 2}.src`);
  });
});
