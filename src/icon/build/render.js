// Render every SVG in the manifest to PNG via resvg (Rust renderer).
const fs = require('fs');
const path = require('path');
const { Resvg } = require('@resvg/resvg-js');

function findRoot() {
  let d = path.resolve(__dirname);
  for (let i = 0; i < 5; i++) {
    if (fs.existsSync(path.join(d, 'output'))) return d;
    d = path.dirname(d);
  }
  return path.resolve(__dirname, '..');
}
const root = findRoot();
const manifest = JSON.parse(fs.readFileSync(path.join(root, 'output/_build/manifest.json'), 'utf8'));

let ok = 0;
for (const item of manifest) {
  const svgPath = path.join(root, item.svg);
  const outPath = path.join(root, item.out);
  const svg = fs.readFileSync(svgPath, 'utf8');
  const resvg = new Resvg(svg, {
    fitTo: { mode: 'width', value: item.size },
    background: 'rgba(0,0,0,0)',
    shapeRendering: 2, // geometricPrecision
  });
  const png = resvg.render().asPng();
  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  fs.writeFileSync(outPath, png);
  ok++;
}
console.log(`rendered ${ok}/${manifest.length} png files`);
