const { buildPoseidon } = require('./node_modules/circomlibjs');

async function run() {
    const poseidon = await buildPoseidon();
    
    // Hash 1
    const h1 = poseidon([1]);
    console.log("h1:", poseidon.F.toString(h1));

    // Hash 2
    const h2 = poseidon([1, 2]);
    console.log("h2:", poseidon.F.toString(h2));
}

run();
