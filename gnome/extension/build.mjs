// Bundles src/extension.ts -> dist/ and assembles a loadable extension folder (metadata, stylesheet, compiled schemas, translations).
import { build } from 'esbuild';
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';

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
// prefs.js: the "Settings" button in GNOME's Extensions app (runs in a GTK process, not the shell).
await build({
    entryPoints: ['src/prefs.ts'],
    outfile: 'dist/prefs.js',
    bundle: true,
    format: 'esm',
    target: 'firefox115',
    external: ['gi://*', 'resource://*'],
    logLevel: 'warning',
});
copyFileSync('metadata.json', 'dist/metadata.json');
copyFileSync('../../LICENSE', 'dist/LICENSE');
// Terminal / Mirror windows run as their own GJS process (VTE and the camera cannot live in the shell).
mkdirSync('dist/popup', { recursive: true });
copyFileSync('popup/dockplus-popup.js', 'dist/popup/dockplus-popup.js');
writeFileSync('dist/stylesheet.css', readFileSync('src/gen/tokens.css', 'utf8') + '\n' + readFileSync('src/stylesheet.css', 'utf8'));
const schema = 'org.gnome.shell.extensions.dockplus.gschema.xml';
const tiles = 'org.gnome.shell.extensions.dockplus.tiles.gschema.xml'; // generated from catalog/tiles-actions.toml
mkdirSync('dist/schemas', { recursive: true });
copyFileSync(`schemas/${schema}`, `dist/schemas/${schema}`);
copyFileSync(`src/gen/${tiles}`, `dist/schemas/${tiles}`);
execFileSync('glib-compile-schemas', ['dist/schemas']);
// Translations: ../../po/<lang>.po -> dist/locale/<lang>/LC_MESSAGES/dockplus.mo (gettext-domain in metadata.json).
const po = '../../po';
for (const f of existsSync(po) ? readdirSync(po).filter(n => n.endsWith('.po')) : []) {
    const dir = `dist/locale/${f.slice(0, -3)}/LC_MESSAGES`;
    mkdirSync(dir, { recursive: true });
    execFileSync('msgfmt', ['-o', `${dir}/dockplus.mo`, `${po}/${f}`]);
}
console.log('built dist/');
