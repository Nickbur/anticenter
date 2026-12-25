// Fuzzes the parsers of outside data (spec 8): each target of `fuzz/fuzz_targets/` runs under libFuzzer (cargo-fuzz)
// for SECONDS, starting from the seeds of `fuzz/seeds/<target>/` and the corpus it kept from earlier builds in
// `target/fuzz/corpus/<target>/`, so every build goes deeper than the last. A crash, a panic or a broken invariant
// fails the build and leaves its input in `target/fuzz/artifacts/<target>/`, for a regression test of the crate.
// No sanitizer: the parsers are safe Rust (`forbid(unsafe_code)`), and without one cargo-fuzz builds on stable Rust;
// debug assertions and overflow checks stay on. The fuzz workspace is not the browser's, so it is linted here too.
//
// Windows is skipped with a warning: libFuzzer does not build reliably with MSVC, and the engine crates are the same
// code on every system, so a build on macOS or Linux, CI's included, fuzzes them for Windows as well.
//
//     node scripts/fuzz.mjs

import { spawn } from 'node:child_process';
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

/** How long each target runs in a build. */
export const SECONDS = 25;

const FLAGS = ['--sanitizer', 'none', '--debug-assertions'];

/** The lines of a failed command that are worth reading: the last ones. */
const LAST_LINES = 60;

/** The names of the fuzz targets under `root`: one file each in `fuzz/fuzz_targets/`. */
export function targets(root) {
    return readdirSync(join(root, 'fuzz', 'fuzz_targets'))
        .filter((file) => file.endsWith('.rs'))
        .map((file) => file.slice(0, -'.rs'.length))
        .sort();
}

/** The arguments of `cargo` that fuzz `target` for SECONDS. */
export function fuzzArgs(target) {
    return [
        'fuzz',
        'run',
        ...FLAGS,
        target,
        `target/fuzz/corpus/${target}`,
        `fuzz/seeds/${target}`,
        '--',
        `-max_total_time=${SECONDS}`,
        `-artifact_prefix=target/fuzz/artifacts/${target}/`,
    ];
}

/** Runs `command` in `cwd` with `env` added to this process's; resolves to its exit status and its output. */
export function execute(command, args, { cwd, env }) {
    return new Promise((resolve) => {
        const child = spawn(command, args, { cwd, env: { ...process.env, ...env } });
        let output = '';
        child.stdout.on('data', (chunk) => (output += chunk));
        child.stderr.on('data', (chunk) => (output += chunk));
        child.on('error', (error) => resolve({ status: 1, output: String(error) }));
        child.on('close', (status) => resolve({ status, output }));
    });
}

function last(output) {
    return output.trimEnd().split('\n').slice(-LAST_LINES).join('\n');
}

/** Lints, builds and fuzzes every target under `root`; resolves to the exit code. */
export async function run(
    root,
    {
        platform = process.platform,
        cpus = availableParallelism(),
        exec = execute,
        write = (text) => process.stdout.write(text),
    } = {},
) {
    if (platform === 'win32') {
        write('warning: fuzzing skipped on Windows: libFuzzer does not build reliably with MSVC\n');
        return 0;
    }
    const folder = join(root, 'target', 'fuzz');
    // Lints and fuzz builds take other flags: apart, neither rebuilds what the other built.
    const lint = { cwd: root, env: { CARGO_TARGET_DIR: join(folder, 'lint') } };
    const build = { cwd: root, env: { CARGO_TARGET_DIR: join(folder, 'target') } };
    const preparation = [
        [['fmt', '--check', '--manifest-path', 'fuzz/Cargo.toml'], lint],
        [['clippy', '--manifest-path', 'fuzz/Cargo.toml', '--all-targets', '--', '-D', 'warnings'], lint],
        [['fuzz', 'build', ...FLAGS], build],
    ];
    for (const [args, options] of preparation) {
        const result = await exec('cargo', args, options);
        if (result.status !== 0) {
            write(`${last(result.output)}\nFAIL fuzz: cargo ${args.join(' ')}\n`);
            return 1;
        }
    }
    const names = targets(root);
    // Half the processors at once, as in OMOS: each target is one process on one processor.
    const width = Math.max(1, Math.floor(cpus / 2));
    let failed = 0;
    for (let start = 0; start < names.length; start += width) {
        const batch = names.slice(start, start + width).map(async (name) => {
            mkdirSync(join(folder, 'corpus', name), { recursive: true });
            mkdirSync(join(folder, 'artifacts', name), { recursive: true });
            const result = await exec('cargo', fuzzArgs(name), build);
            writeFileSync(join(folder, `${name}.log`), result.output);
            if (result.status === 0) {
                const done = result.output.split('\n').findLast((line) => /^#\d+\s+DONE/.test(line));
                write(`ok fuzz: ${name}: ${done}\n`);
                return;
            }
            failed += 1;
            write(`${last(result.output)}\nFAIL fuzz: ${name}: its input is in target/fuzz/artifacts/${name}/\n`);
        });
        await Promise.all(batch);
    }
    return failed === 0 ? 0 : 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    process.exitCode = await run(process.cwd());
}
