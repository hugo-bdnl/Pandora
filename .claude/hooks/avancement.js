// Stop : rappelle de mettre à jour la carte d'avancement quand docs/STATUS.md a changé sans elle.
const { execFileSync } = require('node:child_process');
const { existsSync, readFileSync } = require('node:fs');

const STATUS = 'docs/STATUS.md';
const CARTE = 'docs/avancement/avancement.json';
const RAPPEL = `Mets ${CARTE} à jour puis republie la carte (procédure : docs/avancement/README.md).`;

const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim();
const modifie = (f) => git('status', '--porcelain', '--', f) !== '';
const commitLe = (f) => Number(git('log', '-1', '--format=%ct', '--', f) || 0);

// Rend la raison de bloquer, ou null.
function probleme() {
  if (!existsSync(CARTE)) return null;
  let carte;
  try {
    carte = JSON.parse(readFileSync(CARTE, 'utf8'));
  } catch (e) {
    return `${CARTE} n'est pas un JSON valide : ${e.message}`;
  }
  let noeud = { etapes: carte.etapes };
  for (const nom of carte.ici ?? []) {
    const enfants = noeud.etapes ?? noeud.livrables ?? noeud.lots ?? [];
    noeud = enfants.find((e) => (e.id ?? e.nom) === nom);
    if (!noeud) return `${CARTE} : « ici » désigne « ${nom} », introuvable.`;
  }
  if (modifie(CARTE)) return null;
  if (modifie(STATUS) || commitLe(STATUS) > commitLe(CARTE)) {
    return `${STATUS} a changé depuis la dernière mise à jour de la carte. ${RAPPEL}`;
  }
  return null;
}

let entree = '';
process.stdin.on('data', (d) => (entree += d));
process.stdin.on('end', () => {
  try {
    if (JSON.parse(entree || '{}').stop_hook_active) return; // un seul rappel par tour
    process.chdir(process.env.CLAUDE_PROJECT_DIR || process.cwd());
    const reason = probleme();
    if (reason) console.log(JSON.stringify({ decision: 'block', reason }));
  } catch (e) {
    console.error(`avancement.js : ${e.message}`); // ne bloque jamais la session sur sa propre panne
  }
});
