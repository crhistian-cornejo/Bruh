#!/bin/sh
# A small project with uncommitted changes, to show the review.
set -e
mkdir -p "$1/tienda/src" && cd "$1/tienda"
export GIT_AUTHOR_NAME=Alex GIT_AUTHOR_EMAIL=alex@example.com GIT_COMMITTER_NAME=Alex GIT_COMMITTER_EMAIL=alex@example.com
cat > src/pago.ts <<'T'
import { sumar, IVA } from "./total";

export function pagar(carro: Carro) {
    const lineas = carro.lineas.filter(l => l.unidades > 0);
    const neto = redondear(sumar(lineas));
    const total = redondear(neto * (1 + IVA));
    return { total, moneda: "EUR" };
}
T
printf 'export const IVA = 0.21;\nexport const sumar = (l: Linea[]) => l.reduce((t, x) => t + x.precio * x.unidades, 0);\n' > src/total.ts
printf '# Tienda\n\nEl pago cabe en una pantalla.\n' > README.md
git init -q -b main . && git add . && git commit -qm "Primera versión"
cat > src/pago.ts <<'T'
import { sumar, IVA } from "./total";

/** Redondea una sola vez, al final: antes se perdía un céntimo. */
export function pagar(carro: Carro) {
    const lineas = carro.lineas.filter(l => l.unidades > 0);
    if (lineas.length === 0) throw new Error("El carro está vacío");
    const neto = sumar(lineas);
    const total = redondear(neto * (1 + IVA));
    return { total, moneda: carro.moneda ?? "EUR" };
}
T
printf 'import { pagar } from "./pago";\n\ntest("no pierde un céntimo", () => {\n    expect(pagar(carro(19.99, 3)).total).toBe(72.56);\n});\n' > src/pago.test.ts
printf '# Tienda\n\nEl pago cabe en una pantalla y acepta varias monedas.\n' > README.md
