// How Rusty Rogues is evaluated. The game's own: its bots, what counts as danger, how long a quiet spell may last, and the
// balance goals in docs/design.md as checks. The game is driven through `--serve` (src/serve.rs).
// The parts every game shares are in kit/, which is a copy: see kit/VERSION.
'use strict';
const fs = require('fs'), path = require('path'), { execFile } = require('child_process');
const { Pipe } = require('./kit/pipe.js'), { share, pc, atLeast } = require('./kit/stats.js');
const root = path.join(__dirname, '..'), FPS = 60, clamp = v => Math.max(0, Math.min(1, v));
const EXE = path.join(root, 'target', 'release', process.platform === 'win32' ? 'rusty-rogues.exe' : 'rusty-rogues');

// A build older than the source would be measured under the wrong name.
let checked;
function ready() {
  if (checked) return; if (!fs.existsSync(EXE)) throw new Error('Build the game first: cargo build --release'); const built = fs.statSync(EXE).mtimeMs;
  const newer = d => fs.readdirSync(d, { withFileTypes: true }).some(e => e.isDirectory() ? newer(path.join(d, e.name)) : fs.statSync(path.join(d, e.name)).mtimeMs > built);
  if (newer(path.join(root, 'src'))) throw new Error('The source is newer than the build: cargo build --release'); checked = true;
}

const STYLES = { dive: 'Heads straight for the stairs, fighting only what is in the way.', explore: 'Looks into every corner for loot, hunting nothing down.', clear: 'Kills most of each level before moving on.', 'clear-all': 'Kills everything on each level before moving on.' };
const bots = {}; for (const [s, intent] of Object.entries(STYLES)) { bots[s] = { intent, skill: 'fair', help: 'none beyond never getting lost: it knows the way' }; bots[`${s}:skilled`] = { intent: `${intent} Steps out of blows it sees coming.`, skill: 'high', help: 'it knows the way, and reads every wind-up after 0.2 s' }; }
const KITS = { crypt: 'as a run arrives in the crypt', warden: 'as a run arrives at the Warden', caverns: 'as a run arrives in the caverns', mid: 'the middle depths', deep: 'the deep', late: 'late', endgame: 'the end game' };

async function open({ warp, seed, bot }, more = '') {
  ready(); const p = new Pipe(EXE, ['--serve'], { cwd: root }), flags = [`--seed ${seed}`, warp === 'start' ? '' : KITS[warp] ? `--kit ${warp}` : warp && warp.flags, more, bot && bot !== 'none' ? `--bot ${bot}` : ''];
  if (flags[1] === undefined) { p.close(); throw new Error(`No starting point called ${JSON.stringify(warp)}`); }
  let at; try { at = await p.ask({ open: flags.filter(Boolean).join(' ') }); } catch (e) { p.close(); throw e; }
  const refused = async m => { try { at = await p.ask(m); return null; } catch (e) { return e.message; } };
  return {
    now: () => at.now / FPS, over: () => at.over, text: () => `Depth ${at.look.depth}. ${at.text}`,
    async step(sec) { at = await p.ask({ step: Math.round(sec * FPS) }); return at.events; },
    look() { const l = at.look, crowd = clamp(l.near / 4); return { safety: l.health, pressure: at.over ? 0 : l.near ? Math.max(crowd, 1 - l.health) : 0, depth: l.depth, level: l.level, potions: l.potions, kills: l.kills }; },
    save: () => p.ask('save'), async load(s) { at = await p.ask({ load: s }); },
    act: c => c.play ? refused({ play: c.play }) : 'what it takes is {"play":"a:40 .:60"}', bot: name => refused({ bot: name }), close: () => p.close(),
  };
}

// Draws saved states: one window, for as long as it takes.
async function capture(states, files) {
  ready(); const dir = path.join(__dirname, 'runs', 'shots'); fs.mkdirSync(dir, { recursive: true }); const rel = f => path.relative(root, f).replace(/\\/g, '/');
  const lines = states.map((s, i) => { const f = path.join(dir, `${i}.json`); fs.writeFileSync(f, JSON.stringify(s)); return `--from ${rel(f)} --hold 0 --screenshot ${rel(path.join(dir, `${i}.png`))}`; }), list = path.join(dir, 'list.txt');
  if (lines.some(l => l.split(' ').length !== 6)) throw new Error('The path to eval cannot have spaces in it'); fs.writeFileSync(list, lines.join('\n') + '\n');
  await new Promise((res, rej) => execFile(EXE, ['--batch', rel(list)], { cwd: root, timeout: 120000 }, (e, out, err) => e ? rej(new Error(`${e.message} ${err}`.slice(0, 600))) : res()));
  files.forEach((f, i) => fs.renameSync(path.join(dir, `${i}.png`), f)); // the game writes PNG, and goes by the name
}

const last = r => r.looks[r.looks.length - 1], whole = (R, bot) => R.filter(r => r.bot === bot && r.recipe.warp === 'start' && r.over);
const stat = a => { const m = a.reduce((x, y) => x + y, 0) / a.length; return { m, se: Math.sqrt(Math.max(.25, a.reduce((s, x) => s + (x - m) ** 2, 0) / a.length) / a.length), n: a.length }; };
// Does a go at least `by` levels deeper than b, on average?
const deeper = (R, a, b, by) => { const A = whole(R, a), B = whole(R, b); if (!A.length || !B.length) return null; const x = stat(A.map(r => last(r).depth)), y = stat(B.map(r => last(r).depth)), d = x.m - y.m - by; return { ok: Math.abs(d) < 2 * Math.hypot(x.se, y.se) ? null : d > 0, saw: `${a} ${x.m.toFixed(1)} (${x.n} runs), ${b} ${y.m.toFixed(1)} (${y.n})` }; };

module.exports = {
  id: 'rusty-rogues', title: 'Rusty Rogues', root, rubric: path.join(__dirname, 'rubric.md'),
  promise: 'A real-time roguelike on a grid. One lamp in the dark: every blow is telegraphed, a dodge earns an opening, and no path down is easy. Going deeper without fighting should catch up with you.',
  tempo: { tick: 1 / FPS, look: 1, beat: 10, dull: 25, keep: 20, limit: 1500 }, pictureSize: [1280, 800],
  bots, warps: { start: 'a new run, from town', ...Object.fromEntries(Object.entries(KITS).map(([k, v]) => [k, `--kit ${k}: ${v}`])) },
  signals: {
    safety: { role: 'safety', text: 'health as a share of full' },
    pressure: { role: 'pressure', text: '0 with nothing that has noticed you within 6 tiles, else the larger of how many there are (4 is 1) and how hurt you are' },
    depth: { role: 'info', text: 'depth, 0 is town' }, level: { role: 'info', text: 'your level' }, potions: { role: 'info', text: 'potions left' }, kills: { role: 'info', text: 'kills so far' },
  },
  actions: { play: '{"play":"a:40 .:60"} presses keys for so many frames, 60 a second, as --play does', warp: '{"flags":"--kit warden --hp 50% --spawn rat*3"} as a warp sets up any scene the command line can' },
  aspects: { fights: 'Do fights ask for timing and position, not just trading blows?', pace: 'Do danger and relief alternate, and does each level bring something new?', risk: 'Is there a reason to go on, and a reason to stop, at each stair?', fairness: 'Is each death explained by what came just before it, with an answer that was in hand?' },
  metrics: r => ({ 'depth reached': last(r).depth, 'potions left': last(r).potions }),
  rules: [
    { id: 'B1', text: 'Exploring gets at least 2.5 levels deeper than diving, on average (src/balance.rs).', check: R => deeper(R, 'explore', 'dive', 2.5) },
    { id: 'B2', text: 'Clearing everything gets at least half a level deeper than exploring (src/balance.rs).', check: R => deeper(R, 'clear-all', 'explore', .5) },
    { id: 'B3', text: 'Reading wind-ups gets a clearer deeper.', check: R => deeper(R, 'clear:skilled', 'clear', 0) },
    { id: 'L1', proposed: true, text: 'Nine deaths in ten are seen coming: at least 3 seconds below a safe level of health first.', check: R => { const x = R.filter(r => r.sum.warning !== null); if (!x.length) return null; const p = share(x, r => r.sum.warning >= 3); return { ok: atLeast(p, x.length, .9), saw: `${pc(p)} of ${x.length}` }; } },
  ],
  open, spoil: { how: 'you start at level 30 with 99 potions, so nothing on the way down is a threat', open: o => open(o, '--level 30 --potions 99') }, capture,
};
