// Fetches the test suites the engine's judges read (spec 8, AC51). `suites/manifest.json` names each suite's
// repository, its pinned commit and the folders the tests need. Each suite goes into `suites/<name>`, which git
// ignores, with only those folders: a sparse, shallow fetch, so web-platform-tests costs megabytes, not gigabytes. A
// suite already at its commit is left as it is: after the first build this needs no network.
//
//     node scripts/suites.mjs

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

/** The file in a fetched suite that holds the commit it was fetched at. */
export const MARK = '.fetched-commit';

/** The suites of `manifest` that are missing, or at another commit than the manifest's. */
export function stale(manifest, fetchedAt) {
    return Object.keys(manifest).filter((name) => fetchedAt(name) !== manifest[name].commit);
}

/** The git commands that fetch `suite` into `dir`. */
export function commands(dir, suite) {
    return [
        ['init', '-q', dir],
        ['-C', dir, 'remote', 'add', 'origin', suite.repository],
        ['-C', dir, 'sparse-checkout', 'set', '--cone', ...suite.folders],
        ['-C', dir, 'fetch', '-q', '--depth', '1', '--filter=blob:none', 'origin', suite.commit],
        ['-C', dir, 'checkout', '-q', 'FETCH_HEAD'],
    ];
}

/** Fetches what is stale under `root`; returns the exit code. */
export function run(
    root,
    { git = (args) => spawnSync('git', args, { encoding: 'utf8' }), write = (text) => process.stdout.write(text) } = {},
) {
    const folder = join(root, 'suites');
    const manifest = JSON.parse(readFileSync(join(folder, 'manifest.json'), 'utf8'));
    const markOf = (name) => join(folder, name, MARK);
    const fetchedAt = (name) => (existsSync(markOf(name)) ? readFileSync(markOf(name), 'utf8').trim() : null);
    const names = stale(manifest, fetchedAt);
    for (const name of names) {
        const dir = join(folder, name);
        // A half-fetched suite, or one at the old commit, starts over.
        rmSync(dir, { recursive: true, force: true });
        for (const args of commands(dir, manifest[name])) {
            const result = git(args);
            if (result.status !== 0) {
                write(`FAIL suites: ${name}: git ${args.join(' ')}: ${result.stderr.trim()}\n`);
                return 1;
            }
        }
        writeFileSync(markOf(name), `${manifest[name].commit}\n`);
        write(`ok suites: ${name} fetched at ${manifest[name].commit.slice(0, 10)}\n`);
    }
    if (names.length === 0) write('ok suites: all at their commits\n');
    return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    process.exitCode = run(process.cwd());
}
