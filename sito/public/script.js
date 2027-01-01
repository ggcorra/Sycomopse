// Ricerca dei modelli supportati. Senza testo mostra le marche, con il testo i modelli.
(() => {
  'use strict';
  const dati = window.MODELLI;
  const campo = document.getElementById('campo');
  const stato = document.getElementById('stato');
  const risultati = document.getElementById('risultati');
  const tipi = [...document.querySelectorAll('input[name="tipo"]')];
  if (!dati || !campo) return;

  const piega = (t) => t.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
  const conta = (marche) => marche.reduce((n, m) => n + m.n.length, 0);
  const NOMI = { mouse: 'mouse', tastiere: 'tastiere', cuffie: 'cuffie' };

  // Ogni parola deve comparire nella marca o nel modello: "logitech g502" funziona.
  function cerca(marche, testo) {
    const parole = piega(testo).split(/\s+/).filter(Boolean);
    return marche
      .map(({ m, n }) => ({
        m,
        n: n.filter((modello) => {
          const tutto = piega(`${m} ${modello}`);
          return parole.every((p) => tutto.includes(p));
        }),
      }))
      .filter(({ n }) => n.length);
  }

  function elemento(tag, testo) {
    const e = document.createElement(tag);
    if (testo) e.textContent = testo;
    return e;
  }

  function disegna() {
    const tipo = tipi.find((t) => t.checked).value;
    const testo = campo.value.trim();
    risultati.textContent = '';

    if (!testo) {
      stato.textContent = `${dati[tipo].length} marche. Scegline una o scrivi il modello.`;
      const marche = elemento('div');
      marche.className = 'marche';
      for (const { m } of dati[tipo]) {
        const b = elemento('button', m);
        b.type = 'button';
        b.addEventListener('click', () => {
          campo.value = m;
          disegna();
          campo.focus();
        });
        marche.append(b);
      }
      risultati.append(marche);
      return;
    }

    const trovate = cerca(dati[tipo], testo);
    const altri = tipi
      .map((t) => t.value)
      .filter((t) => t !== tipo)
      .map((t) => [t, conta(cerca(dati[t], testo))])
      .filter(([, n]) => n);
    const quanti = conta(trovate);
    if (quanti) {
      stato.textContent = quanti === 1 ? '1 modello.' : `${quanti} modelli.`;
    } else if (altri.length) {
      const dove = altri.map(([t, n]) => `${n} tra ${t === 'mouse' ? 'i' : 'le'} ${NOMI[t]}`);
      const verbo = altri[0][1] === 1 ? "ce n'è" : 'ce ne sono';
      stato.textContent = `Nessun risultato qui, ma ${verbo} ${dove.join(' e ')}.`;
    } else {
      stato.textContent =
        'Questo modello non è in elenco. Puoi provarlo lo stesso: a volte l’app riconosce anche modelli simili.';
    }
    if (!quanti) return;
    const lista = elemento('div');
    lista.className = 'trovati';
    lista.tabIndex = 0;
    lista.setAttribute('role', 'region');
    lista.setAttribute('aria-label', 'Modelli trovati');
    for (const { m, n } of trovate) {
      const riga = elemento('div');
      riga.append(elemento('h3', m), elemento('p', n.join(', ')));
      lista.append(riga);
    }
    risultati.append(lista);
  }

  for (const t of Object.keys(NOMI)) {
    document.getElementById(`n-${t}`).textContent = conta(dati[t]);
  }
  campo.addEventListener('input', disegna);
  for (const t of tipi) t.addEventListener('change', disegna);
  disegna();
})();
