"""
Modulo Autoclicker ad Altissime Prestazioni & Precisione Hardware.
Supporta:
- Risoluzione sub-millisecondo con timer multimediale Windows a 1ms (1000 Hz) e hybrid spin-wait.
- Modalità Clicks Per Second (CPS) da 1 fino a 200+ CPS (intervallo fino a 1 ms).
- Controllo duty-cycle / hold-time (tempo di pressione tasto) per corretta registrazione nei giochi.
- Algoritmi di randomizzazione: Uniforme, Gaussiano (Box-Muller) e simulazione affaticamento umano anti-cheat.
- Modalità di attivazione: Toggle (F6) o Hold-to-fire (sparo continuo a pressione tasto).
- Modalità Burst (es. raffiche da 3, 5 colpi o illimitati).
- Monitoraggio in tempo reale del CPS reale misurato.
"""

import time
import random
import threading
from collections import deque
from typing import Callable, Optional

from hardware.windows_hook import (
    init_high_resolution_timer,
    restore_high_resolution_timer,
    send_mouse_down,
    send_mouse_up,
    precise_sleep
)


class AutoClicker:
    """
    Motore Autoclicker ad alte prestazioni con precisione sub-millisecondo.
    """

    def __init__(
        self,
        interval_ms: int = 50,
        randomize: bool = False,
        jitter_ms: int = 10,
        button: str = "left",
        mode: str = "toggle",
        human_mode: str = "gaussian",
        hold_duration_ms: int = 5,
        burst_count: int = 0,
        simulate_fatigue: bool = False,
        on_state_change: Optional[Callable[[bool], None]] = None,
        on_cps_update: Optional[Callable[[float], None]] = None
    ):
        self.interval_ms = max(1, int(interval_ms))
        self.randomize = bool(randomize)
        self.jitter_ms = max(0, int(jitter_ms))
        self.button = button
        self.mode = mode                     # "toggle" oppure "hold"
        self.human_mode = human_mode         # "none", "uniform", "gaussian"
        self.hold_duration_ms = max(1, int(hold_duration_ms))
        self.burst_count = max(0, int(burst_count))
        self.simulate_fatigue = bool(simulate_fatigue)

        self.on_state_change = on_state_change
        self.on_cps_update = on_cps_update

        self._running = False
        self._thread: Optional[threading.Thread] = None
        self._lock = threading.Lock()

        # Monitoraggio CPS
        self._click_timestamps = deque(maxlen=2000)
        self._current_cps: float = 0.0

    @property
    def is_running(self) -> bool:
        return self._running

    @property
    def current_cps(self) -> float:
        return self._current_cps

    @property
    def cps(self) -> float:
        """Restituisce il CPS teorico impostato."""
        return 1000.0 / self.interval_ms if self.interval_ms > 0 else 1000.0

    def set_cps(self, target_cps: float) -> None:
        """Imposta la velocità tramite Clicks Per Second."""
        target_cps = max(0.5, min(1000.0, float(target_cps)))
        self.interval_ms = max(1, int(round(1000.0 / target_cps)))

    def set_config(
        self,
        interval_ms: int,
        randomize: bool,
        jitter_ms: int,
        button: str,
        mode: str = "toggle",
        human_mode: str = "gaussian",
        hold_duration_ms: int = 5,
        burst_count: int = 0,
        simulate_fatigue: bool = False
    ) -> None:
        """Aggiorna la configurazione in tempo reale senza dover riavviare il thread."""
        with self._lock:
            self.interval_ms = max(1, int(interval_ms))
            self.randomize = bool(randomize)
            self.jitter_ms = max(0, int(jitter_ms))
            self.button = button
            self.mode = mode
            self.human_mode = human_mode
            self.hold_duration_ms = max(1, int(hold_duration_ms))
            self.burst_count = max(0, int(burst_count))
            self.simulate_fatigue = bool(simulate_fatigue)

    def start(self) -> bool:
        """Avvia il thread dell'autoclicker ad alta precisione."""
        with self._lock:
            if self._running:
                return False
            self._running = True
            self._click_timestamps.clear()
            self._current_cps = 0.0
            self._thread = threading.Thread(target=self._run_loop, daemon=True)
            self._thread.start()

        if self.on_state_change:
            self.on_state_change(True)
        return True

    def stop(self) -> bool:
        """Arresta immediatamente l'autoclicker rilasciando il tasto mouse."""
        with self._lock:
            if not self._running:
                return False
            self._running = False

        # Rilascia per sicurezza il pulsante
        try:
            send_mouse_up(self.button)
        except Exception:
            pass

        self._current_cps = 0.0
        if self.on_cps_update:
            self.on_cps_update(0.0)

        if self.on_state_change:
            self.on_state_change(False)
        return True

    def toggle(self) -> bool:
        """Inverte lo stato attivo/disattivo."""
        if self._running:
            self.stop()
            return False
        else:
            self.start()
            return True

    def _calc_delay(self) -> float:
        """Calcola l'intervallo con distribuzione uniforme o gaussiana."""
        base_sec = self.interval_ms / 1000.0
        if not self.randomize or self.jitter_ms <= 0:
            return base_sec

        jitter_sec = self.jitter_ms / 1000.0

        if self.human_mode == "gaussian":
            # Distribuzione normale: il 99% dei valori cade entro base_sec +/- jitter_sec
            std_dev = jitter_sec / 2.5
            delay = random.gauss(base_sec, std_dev)
        else:
            # Distribuzione uniforme standard
            delay = base_sec + random.uniform(-jitter_sec, jitter_sec)

        return max(0.001, delay)

    def _update_cps(self) -> None:
        """Aggiorna la misura del CPS reale nell'ultimo secondo."""
        now = time.perf_counter()
        self._click_timestamps.append(now)

        cutoff = now - 1.0
        while self._click_timestamps and self._click_timestamps[0] < cutoff:
            self._click_timestamps.popleft()

        self._current_cps = float(len(self._click_timestamps))
        if self.on_cps_update:
            self.on_cps_update(self._current_cps)

    def _run_loop(self) -> None:
        """Loop di click continuo ad altissima precisione con timer Windows 1ms."""
        init_high_resolution_timer()
        consecutive_clicks = 0
        last_cps_time = time.perf_counter()

        def stop_check():
            return not self._running

        try:
            while self._running:
                btn = self.button
                hold_sec = min(self.hold_duration_ms / 1000.0, (self.interval_ms / 1000.0) * 0.6)
                hold_sec = max(0.001, hold_sec)

                # 1. Pressione del tasto
                send_mouse_down(btn)
                precise_sleep(hold_sec, stop_check)

                # 2. Rilascio del tasto
                send_mouse_up(btn)

                # 3. Registra click per calcolo CPS
                consecutive_clicks += 1
                now = time.perf_counter()
                if now - last_cps_time >= 0.15:
                    self._update_cps()
                    last_cps_time = now

                # 4. Gestione Burst
                if self.burst_count > 0 and consecutive_clicks >= self.burst_count:
                    # Pausa di burst prima della serie successiva
                    precise_sleep(max(0.1, self.interval_ms * 3 / 1000.0), stop_check)
                    consecutive_clicks = 0
                    continue

                # 5. Simulazione fatica / micro-pause anti-cheat
                fatigue_pause = 0.0
                if self.simulate_fatigue and (consecutive_clicks % random.randint(25, 55) == 0):
                    fatigue_pause = random.uniform(0.020, 0.050)

                # 6. Attesa restante prima del prossimo click
                total_cycle_sec = self._calc_delay()
                remaining_sec = max(0.0005, total_cycle_sec - hold_sec + fatigue_pause)
                precise_sleep(remaining_sec, stop_check)

        finally:
            restore_high_resolution_timer()
            self._running = False
            try:
                send_mouse_up(self.button)
            except Exception:
                pass
