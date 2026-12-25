import fs from 'node:fs';
import path from 'node:path';
import { zipSync } from 'fflate';
const root = path.resolve('examples');
fs.mkdirSync('artifacts/tools', { recursive: true });
for (const name of fs.readdirSync(root)) {
  const source = path.join(root, name);
  if (!fs.existsSync(path.join(source, 'manifest.yaml'))) continue;
  const entries = {};
  function add(dir, prefix = '') {
    for (const item of fs.readdirSync(dir, { withFileTypes: true })) {
      const excluded = item.isDirectory() ? ['node_modules', 'test', 'tests', '__pycache__', '__macosx'] : ['thumbs.db', 'desktop.ini'];
      const importRules = !prefix && item.isFile() && item.name === '.tooldeckignore';
      if ((!importRules && item.name.startsWith('.')) || excluded.includes(item.name.toLowerCase())) continue;
      const relative = prefix + item.name;
      if (item.isDirectory()) add(path.join(dir, item.name), relative + '/');
      else entries[relative] = fs.readFileSync(path.join(dir, item.name));
    }
  }
  add(source);
  const target = `artifacts/tools/${name}.zip`;
  fs.writeFileSync(target, zipSync(entries));
  console.log(target);
}
