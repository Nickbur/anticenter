import { describe, expect, it } from 'vitest';
import { GROUPS, check, inGroup, run, sourcePath, sum } from './coverage-check.mjs';

/** A file of an llvm-cov summary with `covered` of `count` lines and regions. */
function file(path, covered, count) {
    return {
        filename: `E:\\projects\\anticenter\\src\\${path.replace(/\//g, '\\')}`,
        summary: { lines: { count, covered }, regions: { count, covered } },
    };
}

/** A summary that passes: the model at 90% or more, all files at 85%. */
function report(extra = []) {
    return {
        data: [
            {
                files: [
                    file('model/tabs.rs', 95, 100),
                    file('model/history.rs', 92, 100),
                    file('model/bookmarks.rs', 98, 100),
                    file('ui/toolbar.rs', 100, 100),
                    file('ui/tab_column.rs', 100, 100),
                    file('main.rs', 50, 100),
                    ...extra,
                ],
            },
        ],
    };
}

describe('paths', () => {
    it('reads a file path from src on any system', () => {
        expect(sourcePath('E:\\projects\\anticenter\\src\\model\\tabs.rs')).toBe('model/tabs.rs');
        expect(sourcePath('/Users/dev/anticenter/src/main.rs')).toBe('main.rs');
        expect(sourcePath('main.rs')).toBe('main.rs');
    });

    it('tells the data from the drawing code', () => {
        const [model] = GROUPS;
        expect(inGroup(model, 'model/passwords.rs')).toBe(true);
        expect(inGroup(model, 'ui/passwords.rs')).toBe(false);
        expect(inGroup(model, 'main.rs')).toBe(false);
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

    it('passes with the model at 90% and the whole at 80%', () => {
        const { ok, lines } = check(report());
        expect(ok).toBe(true);
        expect(lines[0]).toBe('ok: all 6 files: lines 89.17% of 600, regions 89.17% of 600 (at least 80%)');
        expect(lines[1]).toBe('ok: model, 3 files: lines 95.00% of 300, regions 95.00% of 300 (at least 90%)');
    });

    it('fails below 80% in all, or below 90% in the model', () => {
        const low = check(report([file('logging.rs', 0, 100)]));
        expect(low.ok).toBe(false);
        expect(low.lines[0]).toMatch(/^FAIL: all 7 files: lines 76\.43% of 700/);
        const group = check(report([file('model/downloads.rs', 30, 100), file('ui/menu.rs', 100, 100)]));
        expect(group.ok).toBe(false);
        expect(group.lines).toContain(
            'FAIL: model, 4 files: lines 78.75% of 400, regions 78.75% of 400 (at least 90%)',
        );
    });

    it('fails when a group finds no file', () => {
        const { ok, lines } = check({ data: [{ files: [file('main.rs', 100, 100)] }] });
        expect(ok).toBe(false);
        expect(lines).toContain("FAIL: model: no file matches, the group's patterns are out of date");
    });
});

describe('the command', () => {
    it('prints the verdict and returns its exit code', () => {
        const out = [];
        const write = (text) => out.push(text);
        expect(
            run(['summary.json'], { read: () => JSON.stringify(report([file('ui/app.rs', 100, 100)])), write }),
        ).toBe(0);
        expect(out.pop()).toMatch(/^ok: all 7 files/);
        expect(run(['summary.json'], { read: () => JSON.stringify(report([file('main.rs', 0, 400)])), write })).toBe(1);
        expect(run([], { write })).toBe(1);
        expect(out.pop()).toBe('FAIL coverage: usage: node scripts/coverage-check.mjs <llvm-cov summary.json>\n');
    });
});
