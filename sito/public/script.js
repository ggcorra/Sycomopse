(() => {
  'use strict';

  /* ------------------------------------------------------------------------
     Vetrina: i numeri sul mouse cambiano la lettura e la descrizione
     ------------------------------------------------------------------------ */
  const FUNZIONI_VETRINA = {
    tasti: {
      etichetta: 'Tasti',
      valore: '5 rimappabili',
      testo: "Rimappa ogni tasto con un'azione, un tasto della tastiera o una combinazione. I tasti fissi restano segnati sulla foto.",
    },
    macro: {
      etichetta: 'Macro',
      valore: 'F9 · F10',
      testo: 'Registra una sequenza con F9 e riproducila con F10, anche con altre finestre aperte.',
    },
    polling: {
      etichetta: 'Polling',
      valore: '8000 Hz',
      testo: "Da 125 a 8000 Hz secondo il modello, con l'intervallo in millisecondi calcolato accanto.",
    },
    sensore: {
      etichetta: 'Sensore',
      valore: '1600 DPI',
      testo: 'Scegli i DPI con lo slider o con i valori rapidi. Il mouse cambia subito, senza premere Salva.',
    },
    batteria: {
      etichetta: 'Batteria',
      valore: '84%',
      testo: 'Livello in tempo reale e stato di carica. Un avviso quando scende sotto la soglia che scegli.',
    },
  };

  const hotspot = [...document.querySelectorAll('.hotspot')];
  const annEtichetta = document.getElementById('annotazione-etichetta');
  const annValore = document.getElementById('annotazione-valore');
  const vetrinaDescrizione = document.getElementById('vetrina-descrizione');

  if (hotspot.length && annEtichetta && annValore && vetrinaDescrizione) {
    for (const bottone of hotspot) {
      bottone.addEventListener('click', () => {
        const funzione = FUNZIONI_VETRINA[bottone.dataset.funzione];
        if (!funzione) return;
        for (const altro of hotspot) {
          altro.setAttribute('aria-pressed', altro === bottone ? 'true' : 'false');
        }
        annEtichetta.textContent = funzione.etichetta;
        annValore.textContent = funzione.valore;
        vetrinaDescrizione.textContent = funzione.testo;
      });
    }
  }

  /* ------------------------------------------------------------------------
     Voce attiva nella sidebar e titolo nella barra in alto
     ------------------------------------------------------------------------ */
  const SEZIONI = ['panoramica', 'funzioni', 'schermate', 'mouse', 'versioni', 'requisiti'];
  const TITOLI = {
    panoramica: 'Panoramica',
    funzioni: 'Funzioni',
    schermate: 'Schermate',
    mouse: 'Mouse supportati',
    versioni: 'Versioni',
    requisiti: 'Requisiti',
  };
  const voci = new Map(
    [...document.querySelectorAll('.nav-voce[data-sezione]')].map((voce) => [voce.dataset.sezione, voce]),
  );
  const titoloSezione = document.getElementById('titolo-sezione');
  let sezioneAttiva = '';
  let destinazione = null;
  let timerDestinazione = null;

  function mostraSezione(id) {
    if (!id || id === sezioneAttiva) return;
    sezioneAttiva = id;
    for (const [chiave, voce] of voci) {
      const attiva = chiave === id;
      voce.classList.toggle('attiva', attiva);
      if (attiva) voce.setAttribute('aria-current', 'location');
      else voce.removeAttribute('aria-current');
    }
    if (titoloSezione) titoloSezione.textContent = TITOLI[id] || '';
  }

  function aggiornaSezione() {
    // Un clic nella sidebar blocca la voce scelta finché lo scorrimento non finisce.
    if (destinazione) {
      mostraSezione(destinazione);
      return;
    }
    let corrente = SEZIONI[0];
    for (const id of SEZIONI) {
      const elemento = document.getElementById(id);
      if (elemento && elemento.getBoundingClientRect().top <= 130) corrente = id;
    }
    const inFondo =
      window.scrollY > 0 &&
      window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 2;
    if (inFondo) corrente = SEZIONI[SEZIONI.length - 1];
    mostraSezione(corrente);
  }

  for (const [id, voce] of voci) {
    voce.addEventListener('click', () => {
      destinazione = id;
      mostraSezione(id);
      clearTimeout(timerDestinazione);
      timerDestinazione = setTimeout(() => {
        destinazione = null;
      }, 900);
    });
  }

  let frameInAttesa = null;
  function programmAggiornamento() {
    if (frameInAttesa !== null) return;
    frameInAttesa = requestAnimationFrame(() => {
      frameInAttesa = null;
      aggiornaSezione();
    });
  }
  window.addEventListener('scroll', programmAggiornamento, { passive: true });
  window.addEventListener('resize', programmAggiornamento);
  aggiornaSezione();
  if (window.location.hash) {
    const iniziale = window.location.hash.slice(1);
    if (SEZIONI.includes(iniziale)) mostraSezione(iniziale);
  }

  /* ------------------------------------------------------------------------
     Schermate: schede in stile controllo segmentato
     ------------------------------------------------------------------------ */
  const schede = [...document.querySelectorAll('[role="tab"]')];
  const schermate = [...document.querySelectorAll('[role="tabpanel"]')];

  function selezionaScheda(scheda, conFocus) {
    for (const s of schede) {
      const attiva = s === scheda;
      s.setAttribute('aria-selected', attiva ? 'true' : 'false');
      s.tabIndex = attiva ? 0 : -1;
    }
    for (const pannello of schermate) {
      pannello.hidden = pannello.dataset.scheda !== scheda.dataset.scheda;
    }
    if (conFocus) scheda.focus();
  }

  schede.forEach((scheda, indice) => {
    scheda.addEventListener('click', () => selezionaScheda(scheda, false));
    scheda.addEventListener('keydown', (evento) => {
      let prossimo = null;
      if (evento.key === 'ArrowRight') prossimo = (indice + 1) % schede.length;
      else if (evento.key === 'ArrowLeft') prossimo = (indice - 1 + schede.length) % schede.length;
      else if (evento.key === 'Home') prossimo = 0;
      else if (evento.key === 'End') prossimo = schede.length - 1;
      if (prossimo === null) return;
      evento.preventDefault();
      selezionaScheda(schede[prossimo], true);
    });
  });

  /* ------------------------------------------------------------------------
     Mouse supportati: elenco per marca e ricerca
     ------------------------------------------------------------------------ */
  const DATI = Array.isArray(window.DATI_MOUSE) ? window.DATI_MOUSE : [];
  const elencoMouse = document.getElementById('elenco-mouse');
  const elencoInterno = document.getElementById('elenco-mouse-interno');
  const vuotoMouse = document.getElementById('vuoto-mouse');
  const campoCerca = document.getElementById('cerca-mouse');
  const conteggioMouse = document.getElementById('conteggio-mouse');

  const fold = (testo) =>
    testo
      .toLowerCase()
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '');

  function evidenzia(testo, query) {
    const frammento = document.createDocumentFragment();
    if (!query) {
      frammento.appendChild(document.createTextNode(testo));
      return frammento;
    }
    const basso = testo.toLowerCase();
    let da = 0;
    let indice = basso.indexOf(query, da);
    if (indice === -1) {
      frammento.appendChild(document.createTextNode(testo));
      return frammento;
    }
    while (indice !== -1) {
      if (indice > da) frammento.appendChild(document.createTextNode(testo.slice(da, indice)));
      const marcatore = document.createElement('mark');
      marcatore.textContent = testo.slice(indice, indice + query.length);
      frammento.appendChild(marcatore);
      da = indice + query.length;
      indice = basso.indexOf(query, da);
    }
    if (da < testo.length) frammento.appendChild(document.createTextNode(testo.slice(da)));
    return frammento;
  }

  function disegnaElenco(valoreCerca) {
    if (!elencoMouse || !elencoInterno || !conteggioMouse) return;
    const query = valoreCerca.trim();
    const queryFold = fold(query);
    const queryEvidenzia = query.length >= 2 ? query.toLowerCase() : '';
    const totaleModelli = DATI.reduce((somma, marca) => somma + marca.n.length, 0);

    const frammento = document.createDocumentFragment();
    let modelli = 0;
    let marche = 0;

    for (const marca of DATI) {
      const marcaCorrisponde = queryFold !== '' && fold(marca.m).includes(queryFold);
      const modelliTrovati = queryFold
        ? marca.n.filter((modello) => fold(modello).includes(queryFold))
        : marca.n;
      if (!marcaCorrisponde && modelliTrovati.length === 0) continue;

      const visibili = marcaCorrisponde ? marca.n : modelliTrovati;
      marche += 1;
      modelli += visibili.length;

      const gruppo = document.createElement('div');
      gruppo.className = 'marca';

      const intestazione = document.createElement('h3');
      const nomeMarca = document.createElement('span');
      nomeMarca.appendChild(evidenzia(marca.m, queryEvidenzia));
      const conta = document.createElement('span');
      conta.className = 'marca-conta';
      conta.textContent = String(visibili.length);
      intestazione.append(nomeMarca, conta);

      const lista = document.createElement('ul');
      for (const modello of visibili) {
        const voce = document.createElement('li');
        voce.appendChild(evidenzia(modello, queryEvidenzia));
        lista.appendChild(voce);
      }

      gruppo.append(intestazione, lista);
      frammento.appendChild(gruppo);
    }

    elencoInterno.textContent = '';
    elencoInterno.appendChild(frammento);
    if (vuotoMouse) vuotoMouse.hidden = modelli !== 0;
    elencoMouse.hidden = modelli === 0;

    if (modelli === 0) {
      conteggioMouse.textContent = query ? 'Nessun modello trovato' : `${totaleModelli} modelli in ${DATI.length} brand`;
    } else if (query) {
      conteggioMouse.textContent = `${modelli} ${modelli === 1 ? 'modello' : 'modelli'} in ${marche} brand`;
    } else {
      conteggioMouse.textContent = `${totaleModelli} modelli in ${DATI.length} brand`;
    }
  }

  if (elencoMouse && elencoInterno && DATI.length) {
    disegnaElenco('');
    if (campoCerca) {
      campoCerca.addEventListener('input', () => disegnaElenco(campoCerca.value));
      campoCerca.addEventListener('search', () => disegnaElenco(campoCerca.value));
    }
  }

  /* ------------------------------------------------------------------------
     Copia degli SHA-256
     ------------------------------------------------------------------------ */
  const statoCopia = document.getElementById('stato-copia');
  let timerBottone = null;
  let timerStato = null;

  async function copiaTesto(testo) {
    try {
      if (navigator.clipboard && window.isSecureContext) {
        await navigator.clipboard.writeText(testo);
        return true;
      }
    } catch (_) {
      /* prova il metodo classico */
    }
    try {
      const area = document.createElement('textarea');
      area.value = testo;
      area.setAttribute('readonly', '');
      area.style.position = 'fixed';
      area.style.top = '-1000px';
      area.style.opacity = '0';
      document.body.appendChild(area);
      area.select();
      const esito = document.execCommand('copy');
      area.remove();
      return esito;
    } catch (_) {
      return false;
    }
  }

  for (const bottone of document.querySelectorAll('[data-copia]')) {
    bottone.addEventListener('click', async () => {
      const esito = await copiaTesto(bottone.dataset.copia || '');
      const gruppo = bottone.closest('.hash-gruppo');
      const nome = gruppo ? gruppo.querySelector('.hash-nome') : null;
      const etichetta = nome ? nome.textContent : 'SHA-256';
      if (esito) {
        bottone.classList.add('copiato');
        if (statoCopia) statoCopia.textContent = `${etichetta} copiato negli appunti`;
        clearTimeout(timerBottone);
        timerBottone = setTimeout(() => bottone.classList.remove('copiato'), 2200);
      } else if (statoCopia) {
        statoCopia.textContent = 'Copia non riuscita: seleziona il codice e copialo a mano.';
      }
      clearTimeout(timerStato);
      timerStato = setTimeout(() => {
        if (statoCopia) statoCopia.textContent = '';
      }, 3200);
    });
  }
})();
