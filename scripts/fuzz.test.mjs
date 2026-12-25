import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { SECONDS, execute, fuzzArgs, run, targets } from './fuzz.mjs';

let roots = [];

/** A repository root whose fuzz workspace has the targets `names`. */
function rootWith(names) {
    const root = mkdtempSync(join(tmpdir(), 'anticenter-fuzz-'));
    roots.push(root);
    mkdirSync(join(root, 'fuzz', 'fuzz_targets'), { recursive: true });
    for (const name of names) writeFileSync(join(root, 'fuzz', 'fuzz_targets', `${name}.rs`), '');
    writeFileSync(join(root, 'fuzz', 'fuzz_targets', 'README'), '');
    return root;
}

/** A cargo that logs each call and answers with what `answer` gives for its arguments. */
function fakeCargo(log, answer = () => ({ status: 0, output: '#1200\tDONE   cov: 9\n' })) {
    return async (command, args, options) => {
        log.push({ command, args, dir: options.env.CARGO_TARGET_DIR });
        return answer(args);
    };
}

afterEach(() => {
    for (const root of roots) rmSync(root, { recursive: true, force: true });
    roots = [];
});

describe('the targets', () => {
    it('are the Rust files of fuzz/fuzz_targets, by name', () => {
        expect(targets(rootWith(['html_tree', 'encoding_sniff']))).toEqual(['encoding_sniff', 'html_tree']);
    });

    it('run from their seeds and corpus, keeping what crashes them', () => {
        expect(fuzzArgs('html_tree')).toEqual([
            'fuzz',
            'run',
            '--sanitizer',
            'none',
            '--debug-assertions',
            'html_tree',
            'target/fuzz/corpus/html_tree',
            'fuzz/seeds/html_tree',
            '--',
            `-max_total_time=${SECONDS}`,
            '-artifact_prefix=target/fuzz/artifacts/html_tree/',
        ]);
    });
});

describe('the command', () => {
    it('skips Windows with a warning and runs nothing', async () => {
        const log = [];
        const out = [];
        const code = await run(rootWith(['a']), { platform: 'win32', exec: fakeCargo(log), write: (t) => out.push(t) });
        expect(code).toBe(0);
        expect(log).toEqual([]);
        expect(out.join('')).toMatch(/^warning: fuzzing skipped on Windows/);
    });

    it('lints and builds once, then fuzzes every target and keeps its log', async () => {
        const root = rootWith(['b', 'a']);
        const log = [];
        const out = [];
        const code = await run(root, { platform: 'darwin', cpus: 8, exec: fakeCargo(log), write: (t) => out.push(t) });
        expect(code).toBe(0);
        const lint = join(root, 'target', 'fuzz', 'lint');
        const build = join(root, 'target', 'fuzz', 'target');
        expect(log.map((call) => [call.args.slice(0, 2).join(' '), call.dir])).toEqual([
            ['fmt --check', lint],
            ['clippy --manifest-path', lint],
            ['fuzz build', build],
            ['fuzz run', build],
            ['fuzz run', build],
        ]);
        expect(out.join('')).toBe('ok fuzz: a: #1200\tDONE   cov: 9\nok fuzz: b: #1200\tDONE   cov: 9\n');
        expect(readFileSync(join(root, 'target', 'fuzz', 'a.log'), 'utf8')).toContain('DONE');
        expect(existsSync(join(root, 'target', 'fuzz', 'corpus', 'b'))).toBe(true);
        expect(existsSync(join(root, 'target', 'fuzz', 'artifacts', 'b'))).toBe(true);
    });

    it('fuzzes half as many targets at once as there are processors', async () => {
        let running = 0;
        let most = 0;
        const exec = async (command, args) => {
            if (args[1] !== 'run') return { status: 0, output: '' };
            running += 1;
            most = Math.max(most, running);
            await new Promise((resolve) => setTimeout(resolve, 5));
            running -= 1;
            return { status: 0, output: '#1\tDONE\n' };
        };
        await run(rootWith(['a', 'b', 'c', 'd', 'e']), { platform: 'linux', cpus: 4, exec, write: () => {} });
        expect(most).toBe(2);
        most = 0;
        await run(rootWith(['a', 'b']), { platform: 'linux', cpus: 1, exec, write: () => {} });
        expect(most).toBe(1);
    });

    it('stops at a lint or a build that fails, with the end of its output', async () => {
        const log = [];
        const out = [];
        const answer = (args) =>
            args[0] === 'clippy' ? { status: 101, output: 'error: unused import\n' } : { status: 0, output: '' };
        const code = await run(rootWith(['a']), {
            platform: 'darwin',
            exec: fakeCargo(log, answer),
            write: (t) => out.push(t),
        });
        expect(code).toBe(1);
        expect(log).toHaveLength(2);
        expect(out.join('')).toContain('error: unused import\nFAIL fuzz: cargo clippy --manifest-path fuzz/Cargo.toml');
    });

    it('fails on a target that crashes and still fuzzes the others', async () => {
        const log = [];
        const out = [];
        const crash = Array.from({ length: 80 }, (_, line) => `line ${line}`).join('\n');
        const answer = (args) =>
            args[5] === 'a' ? { status: 77, output: `${crash}\n` } : { status: 0, output: '#5\tDONE\n' };
        const code = await run(rootWith(['a', 'b']), {
            platform: 'darwin',
            cpus: 2,
            exec: fakeCargo(log, answer),
            write: (t) => out.push(t),
        });
        expect(code).toBe(1);
        const text = out.join('');
        expect(text).toContain('line 79\nFAIL fuzz: a: its input is in target/fuzz/artifacts/a/');
        expect(text).not.toContain('line 19\n');
        expect(text).toContain('ok fuzz: b: #5\tDONE');
    });
});

describe('running a program', () => {
    it('gives its exit status and everything it wrote', async () => {
        const script = 'process.stdout.write("out "); process.stderr.write("err"); process.exit(3)';
        const result = await execute(process.execPath, ['-e', script], { cwd: tmpdir(), env: { ANTICENTER: '1' } });
        expect(result).toEqual({ status: 3, output: 'out err' });
    });

    it('fails when the program is missing', async () => {
        const result = await execute(join(tmpdir(), 'no-such-program'), [], { cwd: tmpdir(), env: {} });
        expect(result.status).not.toBe(0);
    });
});
