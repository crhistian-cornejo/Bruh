import { readFileSync } from 'node:fs';
import root from '../../../../registry.json';
import catalog from './registry.json';

const base = 'apps/web/src/catalog/';
export const read = (path: string) => readFileSync('src/catalog/' + path, 'utf8');
export const items = catalog.items.map(item => ({
  ...item, files: item.files.map(file => ({ ...file, path: base + file.path, content: read(file.path) })),
}));
export const registry = { $schema: root.$schema, name: root.name, homepage: root.homepage,
  items: items.map(item => ({ ...item, files: item.files.map(({ content, ...file }) => file) })) };
