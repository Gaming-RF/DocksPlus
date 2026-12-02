// Bundles src/extension.ts -> dist/ and assembles a loadable extension folder (metadata + stylesheet).
import { build } from 'esbuild';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';

mkdirSync('dist', { recursive: true });
await build({
    entryPoints: ['src/extension.ts'],
    outfile: 'dist/extension.js',
    bundle: true,
    format: 'esm',
    target: 'firefox115', // GJS 1.80 = SpiderMonkey 115
    external: ['gi://*', 'resource://*'],
    logLevel: 'warning',
});
copyFileSync('metadata.json', 'dist/metadata.json');
writeFileSync('dist/stylesheet.css', readFileSync('src/gen/tokens.css', 'utf8') + '\n' + readFileSync('src/stylesheet.css', 'utf8'));
console.log('built dist/');
