import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { MARK, commands, run, stale } from './suites.mjs';

const OLD = 'a'.repeat(40);
const NEW = 'b'.repeat(40);

let roots = [];

/** A repository root with `suites/manifest.json`. */
function rootWith(manifest) {
    const root = mkdtempSync(join(tmpdir(), 'anticenter-suites-'));
    roots.push(root);
    mkdirSync(join(root, 'suites'));
    writeFileSync(join(root, 'suites', 'manifest.json'), JSON.stringify(manifest));
    return root;
}

/** A git that does what the real one would to the folder, offline, and logs each command. */
function fakeGit(log) {
    return (args) => {
        log.push(args);
        if (args[0] === 'init') mkdirSync(args[2], { recursive: true });
        if (args.includes('checkout')) writeFileSync(join(args[1], 'tokenizer.test'), '{}');
        return { status: 0, stderr: '' };
    };
}

afterEach(() => {
    for (const root of roots) rmSync(root, { recursive: true, force: true });
    roots = [];
});

describe('what is stale', () => {
    it('is a suite never fetched or fetched at another commit', () => {
        const manifest = { a: { commit: NEW }, b: { commit: NEW }, c: { commit: NEW } };
        const at = { a: NEW, b: OLD };
        expect(stale(manifest, (name) => at[name] ?? null)).toEqual(['b', 'c']);
    });

    it('fetches only the folders, at the commit, without history', () => {
        const suite = { repository: 'https://example.com/tests', commit: NEW, folders: ['tokenizer', 'encoding'] };
        expect(commands('suites/h', suite)).toEqual([
            ['init', '-q', 'suites/h'],
            ['-C', 'suites/h', 'remote', 'add', 'origin', 'https://example.com/tests'],
            ['-C', 'suites/h', 'sparse-checkout', 'set', '--cone', 'tokenizer', 'encoding'],
            ['-C', 'suites/h', 'fetch', '-q', '--depth', '1', '--filter=blob:none', 'origin', NEW],
            ['-C', 'suites/h', 'checkout', '-q', 'FETCH_HEAD'],
        ]);
    });
});

describe('the command', () => {
    it('fetches a missing suite once and then leaves it alone', () => {
        const root = rootWith({
            'html5lib-tests': { repository: 'https://example.com/h', commit: NEW, folders: ['tokenizer'] },
        });
        const log = [];
        const lines = [];
        const write = (text) => lines.push(text);
        expect(run(root, { git: fakeGit(log), write })).toBe(0);
        expect(log).toHaveLength(5);
        expect(readFileSync(join(root, 'suites', 'html5lib-tests', MARK), 'utf8')).toBe(`${NEW}\n`);
        expect(lines).toEqual(['ok suites: html5lib-tests fetched at bbbbbbbbbb\n']);
        expect(run(root, { git: fakeGit(log), write })).toBe(0);
        expect(log).toHaveLength(5);
        expect(lines.pop()).toBe('ok suites: all at their commits\n');
    });

    it('starts a suite at an old commit over', () => {
        const root = rootWith({ wpt: { repository: 'https://example.com/w', commit: NEW, folders: ['html'] } });
        const dir = join(root, 'suites', 'wpt');
        mkdirSync(dir);
        writeFileSync(join(dir, MARK), `${OLD}\n`);
        writeFileSync(join(dir, 'left-over.dat'), '');
        expect(run(root, { git: fakeGit([]), write: () => {} })).toBe(0);
        expect(existsSync(join(dir, 'left-over.dat'))).toBe(false);
        expect(readFileSync(join(dir, MARK), 'utf8')).toBe(`${NEW}\n`);
    });

    it('stops at the git command that failed and marks nothing', () => {
        // A repository that does not exist fails at the fetch, with the real git and no network.
        const root = rootWith({
            gone: { repository: join(tmpdir(), 'no-such-repository'), commit: NEW, folders: ['tokenizer'] },
        });
        const lines = [];
        expect(run(root, { write: (text) => lines.push(text) })).toBe(1);
        expect(lines[0]).toMatch(/^FAIL suites: gone: git -C .* fetch -q --depth 1 --filter=blob:none origin b+: \S/);
        expect(existsSync(join(root, 'suites', 'gone', MARK))).toBe(false);
    });

    it('says so on the terminal by default', () => {
        const root = rootWith({});
        expect(run(root)).toBe(0);
    });
});
