import { describe, expect, it } from 'vitest';
import { GROUPS, check, inGroup, run, sourcePath, sum } from './coverage-check.mjs';

const ROOT = 'E:\\projects\\anticenter';

/** A file of an llvm-cov summary with `covered` of `count` lines and regions, by its path from the root. */
function file(path, covered, count) {
    return {
        filename: `${ROOT}\\${path.replace(/\//g, '\\')}`,
        summary: { lines: { count, covered }, regions: { count, covered } },
    };
}

/** A summary that passes: the model and the engine at 90% or more, all files at 85%. */
function report(extra = []) {
    return {
        data: [
            {
                files: [
                    file('src/model/tabs.rs', 95, 100),
                    file('src/model/history.rs', 92, 100),
                    file('src/model/bookmarks.rs', 98, 100),
                    file('src/ui/toolbar.rs', 100, 100),
                    file('src/ui/tab_column.rs', 100, 100),
                    file('src/main.rs', 50, 100),
                    file('crates/anticenter-gc/src/heap.rs', 96, 100),
                    file('crates/anticenter-gc/src/lib.rs', 100, 100),
                    ...extra,
                ],
            },
        ],
    };
}

describe('paths', () => {
    it('reads a path from the repository root on any system', () => {
        expect(sourcePath('E:\\projects\\anticenter\\src\\model\\tabs.rs', ROOT)).toBe('src/model/tabs.rs');
        expect(sourcePath('/Users/dev/anticenter/crates/anticenter-gc/src/heap.rs', '/Users/dev/anticenter/')).toBe(
            'crates/anticenter-gc/src/heap.rs',
        );
        expect(sourcePath('main.rs', ROOT)).toBe('main.rs');
    });

    it('tells the data and the engine from the drawing code', () => {
        const [model, engine] = GROUPS;
        expect(inGroup(model, 'src/model/passwords.rs')).toBe(true);
        expect(inGroup(model, 'src/ui/passwords.rs')).toBe(false);
        expect(inGroup(engine, 'crates/anticenter-gc/src/heap.rs')).toBe(true);
        expect(inGroup(engine, 'src/main.rs')).toBe(false);
    });

    it('leaves out what a group excepts', () => {
        const group = { name: 'some', files: [/^a\//], except: [/^a\/b\.rs$/] };
        expect(inGroup(group, 'a/c.rs')).toBe(true);
        expect(inGroup(group, 'a/b.rs')).toBe(false);
    });
});

describe('the verdict', () => {
    it('adds files up and counts an empty set as whole', () => {
        const total = sum([file('a.rs', 1, 4), file('b.rs', 3, 4)]);
        expect(total.lines).toEqual({ count: 8, covered: 4, percent: 50 });
        expect(sum([]).regions.percent).toBe(100);
    });

    it('passes with the logic groups at 90% and the whole at 80%', () => {
        const { ok, lines } = check(report(), ROOT);
        expect(ok).toBe(true);
        expect(lines).toEqual([
            'ok: all 8 files: lines 91.38% of 800, regions 91.38% of 800 (at least 80%)',
            'ok: model, 3 files: lines 95.00% of 300, regions 95.00% of 300 (at least 90%)',
            'ok: engine, 2 files: lines 98.00% of 200, regions 98.00% of 200 (at least 90%)',
        ]);
    });

    it('fails below 80% in all, or below 90% in a group', () => {
        const low = check(report([file('src/logging.rs', 0, 300)]), ROOT);
        expect(low.ok).toBe(false);
        expect(low.lines[0]).toMatch(/^FAIL: all 9 files: lines 66\.45% of 1100/);
        const model = check(report([file('src/model/downloads.rs', 30, 100)]), ROOT);
        expect(model.lines).toContain(
            'FAIL: model, 4 files: lines 78.75% of 400, regions 78.75% of 400 (at least 90%)',
        );
        const engine = check(report([file('crates/anticenter-gc/src/roots.rs', 50, 100)]), ROOT);
        expect(engine.ok).toBe(false);
        expect(engine.lines).toContain(
            'FAIL: engine, 3 files: lines 82.00% of 300, regions 82.00% of 300 (at least 90%)',
        );
    });

    it('fails when a group finds no file', () => {
        const { ok, lines } = check({ data: [{ files: [file('src/main.rs', 100, 100)] }] }, ROOT);
        expect(ok).toBe(false);
        expect(lines).toContain("FAIL: model: no file matches, the group's patterns are out of date");
        expect(lines).toContain("FAIL: engine: no file matches, the group's patterns are out of date");
    });
});

describe('the command', () => {
    it('prints the verdict and returns its exit code', () => {
        const out = [];
        const write = (text) => out.push(text);
        const read = (extra) => () => JSON.stringify(report(extra));
        expect(run(['summary.json'], { read: read([file('src/ui/app.rs', 100, 100)]), write, root: ROOT })).toBe(0);
        expect(out.pop()).toMatch(/^ok: all 9 files/);
        expect(run(['summary.json'], { read: read([file('src/main.rs', 0, 800)]), write, root: ROOT })).toBe(1);
        expect(run([], { write })).toBe(1);
        expect(out.pop()).toBe('FAIL coverage: usage: node scripts/coverage-check.mjs <llvm-cov summary.json>\n');
    });

    it('reads the paths from the folder it runs in', () => {
        const out = [];
        const summary = { data: [{ files: [file('src/model/tabs.rs', 100, 100)] }] };
        run(['summary.json'], { read: () => JSON.stringify(summary), write: (text) => out.push(text) });
        expect(out.pop()).toContain('FAIL: engine: no file matches');
    });
});
