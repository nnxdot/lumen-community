// Round 17, lane visuals: Sam's picture 29 as replies. Claude Code, asked to show every visual, wrote each one as
// inline code after its label; these are that reply in the three ways an agent writes it: `inline` (single backticks,
// as the picture shows), `ticks` (```lumen-visual on its label's line, the closing ``` on a line of its own, which
// Markdown also reads as inline code), and `fenced` (the label, then the fence on the next line with no blank line).
// The model and the picture are named from a PC's home folder, `C:~/…`, as she saw it (mock/reply.ts serves them).

const VIS = [
  ['Line chart', { type: 'line', title: 'Line chart: messages per day', data: [{ label: 'Mon', value: 12, series: 'You' }, { label: 'Tue', value: 18, series: 'You' }, { label: 'Wed', value: 9, series: 'You' }, { label: 'Thu', value: 24, series: 'You' }, { label: 'Mon', value: 20, series: 'Claude' }, { label: 'Tue', value: 26, series: 'Claude' }, { label: 'Wed', value: 15, series: 'Claude' }, { label: 'Thu', value: 31, series: 'Claude' }] }],
  ['Area chart', { type: 'area', title: 'Area chart: agents running', data: [{ label: '9am', value: 1 }, { label: '10am', value: 3 }, { label: '11am', value: 5 }, { label: '12pm', value: 2 }, { label: '1pm', value: 6 }, { label: '2pm', value: 4 }] }],
  ['Pie chart', { type: 'pie', title: 'Pie chart: tools by planet', data: [{ label: 'Higgsfield', value: 180 }, { label: 'Paper', value: 38 }, { label: 'Roblox', value: 34 }, { label: 'Lumen', value: 33 }, { label: 'Slack', value: 24 }, { label: 'Other', value: 20 }] }],
  ['Number cards', { type: 'metrics', title: 'Number cards', data: [{ label: 'Lumen tools', value: 33, delta: '+2' }, { label: 'Planets', value: 10 }, { label: 'Visual types', value: 15, delta: 'new' }, { label: 'Servers offline', value: 1, delta: 'Umbrel' }] }],
  ['Progress bar', { type: 'progress', title: 'Progress bar: this demo', value: 0.9 }],
  ['Table', { type: 'table', title: 'Table: access levels', columns: ['Level', 'Reads', 'Edits files', 'Runs commands'], rows: [['Plan', 'Yes', 'No', 'No'], ['Auto-edit', 'Yes', 'Yes', 'Asks'], ['Auto', 'Yes', 'Yes', 'Yes, safe ones'], ['Full access', 'Yes', 'Yes', 'Yes']] }],
  ['Timeline', { type: 'timeline', title: 'Timeline: this chat', data: [{ label: 'Tool map', detail: 'Made lumen-map.html' }, { label: '3D universe', detail: 'Made lumen-universe.html' }, { label: 'Chat samples', detail: 'Text, lists, tables' }, { label: 'Now', detail: 'Every visual type' }] }],
  ['Map', { type: 'map', title: 'Map: some big cities', data: [{ lat: 40.71, lon: -74.0, label: 'New York' }, { lat: 51.51, lon: -0.13, label: 'London' }, { lat: 35.68, lon: 139.69, label: 'Tokyo' }, { lat: -33.87, lon: 151.21, label: 'Sydney' }, { lat: -23.55, lon: -46.63, label: 'São Paulo' }] }],
  ['3D dot chart (drag to spin)', { type: 'scatter3d', title: '3D dots: two star clusters', data: [{ x: 1, y: 2, z: 1, series: 'Blue' }, { x: 2, y: 1, z: 2, series: 'Blue' }, { x: 1.5, y: 1.5, z: 1.2, series: 'Blue' }, { x: 2.2, y: 2.4, z: 1.6, series: 'Blue' }, { x: 1.2, y: 1.1, z: 2.3, series: 'Blue' }, { x: 6, y: 5, z: 6, series: 'Pink' }, { x: 5, y: 6, z: 5.5, series: 'Pink' }, { x: 6.5, y: 5.5, z: 5, series: 'Pink' }, { x: 5.5, y: 4.8, z: 6.4, series: 'Pink' }, { x: 6.2, y: 6.3, z: 6.1, series: 'Pink' }] }],
  ['3D model (drag to spin). I made this planet just now.', { type: 'model', title: '3D model: ringed planet', path: 'C:~/Documents/Certael/lumen-demo/planet.obj' }],
  ['Picture', { type: 'image', title: 'Picture: the universe screenshot', path: 'C:~/Documents/Certael/lumen-universe.png' }],
];
const MINDMAP = 'mindmap\n  root((Lumen))\n    Threads\n      Start agents\n      Ask and wait\n    Schedules\n    Bots\n      Lumi\n    Visuals\n      Charts\n      3D models';
const TOP = 'Here is every visual type Lumen draws:';

export const VISUAL_COUNT = VIS.length + 1;

export const R17 = {
  inline: [TOP, ...VIS.map(([l, o]) => `**${l}** \`lumen-visual ${JSON.stringify(o)}\``), '**Diagram (Mermaid)** `mermaid graph TD; Lumen-->Threads; Lumen-->Schedules; Lumen-->Bots; Bots-->Lumi; Lumen-->Visuals`'].join('\n\n'),
  ticks: [TOP, ...VIS.map(([l, o]) => `**${l}** \`\`\`lumen-visual\n${JSON.stringify(o)}\n\`\`\``), `**Diagram (Mermaid)** \`\`\`mermaid\n${MINDMAP}\n\`\`\``].join('\n\n'),
  fenced: [TOP, ...VIS.map(([l, o]) => `**${l}**\n\`\`\`lumen-visual\n${JSON.stringify(o)}\n\`\`\``), `**Diagram (Mermaid)**\n\`\`\`mermaid\n${MINDMAP}\n\`\`\``].join('\n\n'),
  // Her picture 40 (an Antigravity reply), then the rest of what GitHub draws, as agents write it.
  md: [
    "I built you **Bile & GeoCities** and saved it to Lumen's themes folder:",
    '[bile-geocities.json](file:///C:~/AppData/Roaming/LumenNext/themes/bile-geocities.json)\n[versions/bile-geocities.json](file:///C:~/AppData/Roaming/LumenNext/themes/versions/bile-geocities.json)\n### Why it didn\'t flash onto your screen immediately\nLumen\'s live MCP `theme` tool isn\'t attached to this session, so the engine won\'t hot-load it until it reloads.',
    'Steps:\n1. Open [the theme file](src/theme.ts:12) or read [the docs][docs].\n2. Run it:\n   ```sh\n   lumen settings defaultTheme=bile-geocities\n   ```\n3. Press <kbd>Ctrl</kbd>+<kbd>K</kbd>, then pick it.[^1]',
    '> A quote with more inside:\n> > Lumen draws a quote in a quote,\n> - and a list in a quote.',
    'Setext title\n---',
    'H<sub>2</sub>O, x<sup>2</sup>, Tom &amp; Jerry &copy; 2026, ~~old~~ new, [Installation](#installation), www.example.com and <someone@example.com>.',
    '[docs]: https://lumen.example/docs\n[^1]: Ctrl K is the command menu.',
  ].join('\n\n'),
  // What must stay code: bad JSON, a word that only starts like one, a list item with a visual inside it.
  edge: [
    'Not visuals: `lumen-visual {"type": "line", "data": [}` and `visual {not json}` and `lumen-visual {"title": "no type"}` and `mermaid is a tool`.',
    '- A list item with one: `lumen-visual {"type":"progress","title":"Inside a list","value":0.4}`',
    '- and the next item',
  ].join('\n\n'),
};
