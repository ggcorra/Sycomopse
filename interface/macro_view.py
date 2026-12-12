"""
Vista completa per Macro e Automazioni:
1. Autoclicker ad alta precisione con jitter randomizzato e attivazione globale.
2. Registratore di macro per click, coordinate cursore e tastiera con ritardi reali.
3. Editor interattivo della sequenza registrata (modifica ritardi, eliminazione step).
4. Riproduttore con loop configurabile (ripetizioni fisse o infinito) e hotkey globali.
"""

from typing import Dict, Any, List, Optional
from PySide6.QtWidgets import (
    QWidget, QVBoxLayout, QHBoxLayout, QLabel, QPushButton,
    QFrame, QSpinBox, QDoubleSpinBox, QCheckBox, QComboBox, QTableWidget,
    QTableWidgetItem, QHeaderView, QInputDialog, QMessageBox,
    QAbstractItemView, QGridLayout
)
from PySide6.QtCore import Qt, Signal, QTimer


class MacroView(QWidget):
    """
    Componente interfaccia per Autoclicker e gestione/registrazione/editing macro.
    """

    autoclicker_config_changed = Signal(dict)
    autoclicker_toggled = Signal(bool)

    macro_record_started = Signal(bool)   # record_moves
    macro_record_stopped = Signal()
    macro_play_started = Signal(str, int) # (macro_name, loop_count)
    macro_play_stopped = Signal()
    macro_saved = Signal(str, dict)       # (macro_name, data)
    macro_deleted = Signal(str)

    def __init__(self, parent: Optional[QWidget] = None):
        super().__init__(parent)
        self.macros_data: Dict[str, Any] = {}
        self.current_steps: List[Dict[str, Any]] = []
        self.is_recording = False
        self.is_playing = False
        self._block_signals = False
        self._updating_speed = False
        self._setup_ui()

    def _setup_ui(self) -> None:
        layout = QVBoxLayout(self)
        layout.setContentsMargins(24, 24, 24, 24)
        layout.setSpacing(16)

        # -------------------------------------------------------------
        # SEZIONE 1: AUTOCLICKER AD ALTE PRESTAZIONI (SUB-MS & ANTI-CHEAT)
        # -------------------------------------------------------------
        ac_card = QFrame()
        ac_card.setProperty("class", "card")
        ac_layout = QVBoxLayout(ac_card)
        ac_layout.setSpacing(14)

        # Header Autoclicker con monitor CPS live e stato
        ac_header = QHBoxLayout()
        ac_title = QLabel("⚡ Autoclicker da Competizione (Precisione Sub-ms & Protocollo 1000Hz)")
        ac_title.setStyleSheet("font-size: 16px; font-weight: bold; color: #00FF66;")
        ac_header.addWidget(ac_title)
        ac_header.addStretch()

        self.lbl_ac_cps = QLabel("0.0 CPS")
        self.lbl_ac_cps.setToolTip("Frequenza reale misurata negli ultimi click")
        self.lbl_ac_cps.setStyleSheet("""
            background-color: #122416; color: #00FF66;
            padding: 4px 10px; border-radius: 4px; font-weight: bold; font-size: 12px;
            border: 1px solid #00AA44;
        """)
        ac_header.addWidget(self.lbl_ac_cps)

        self.lbl_ac_status = QLabel("INATTIVO")
        self.lbl_ac_status.setStyleSheet("""
            background-color: #2b2b2b; color: #888888;
            padding: 4px 10px; border-radius: 4px; font-weight: bold; font-size: 11px;
        """)
        ac_header.addWidget(self.lbl_ac_status)
        ac_layout.addLayout(ac_header)

        # Barra Preset Rapidi
        presets_layout = QHBoxLayout()
        presets_lbl = QLabel("Preset Rapidi:")
        presets_lbl.setStyleSheet("font-weight: 600; color: #aaaaaa; font-size: 12px;")
        presets_layout.addWidget(presets_lbl)

        btn_preset_mc = QPushButton("🎮 Minecraft PvP (16 CPS)")
        btn_preset_mc.setProperty("class", "btn-secondary")
        btn_preset_mc.clicked.connect(lambda: self._apply_preset(62, 16.0, 10, "gaussian", True))
        presets_layout.addWidget(btn_preset_mc)

        btn_preset_tactical = QPushButton("🎯 Tactical Shooter (10 CPS)")
        btn_preset_tactical.setProperty("class", "btn-secondary")
        btn_preset_tactical.clicked.connect(lambda: self._apply_preset(100, 10.0, 15, "gaussian", False))
        presets_layout.addWidget(btn_preset_tactical)

        btn_preset_speed = QPushButton("⚡ Ultra Speed (50 CPS)")
        btn_preset_speed.setProperty("class", "btn-secondary")
        btn_preset_speed.clicked.connect(lambda: self._apply_preset(20, 50.0, 3, "uniform", False))
        presets_layout.addWidget(btn_preset_speed)

        btn_preset_1000 = QPushButton("🚀 1000Hz Beast (100 CPS)")
        btn_preset_1000.setProperty("class", "btn-secondary")
        btn_preset_1000.clicked.connect(lambda: self._apply_preset(10, 100.0, 0, "none", False))
        presets_layout.addWidget(btn_preset_1000)

        presets_layout.addStretch()
        ac_layout.addLayout(presets_layout)

        # Griglia Parametri Dettagliati
        grid_params = QGridLayout()
        grid_params.setHorizontalSpacing(16)
        grid_params.setVerticalSpacing(10)

        # Colonna 1: Velocità (Intervallo & CPS sincronizzati)
        lbl_speed = QLabel("Velocità di Click:")
        lbl_speed.setStyleSheet("font-weight: bold;")
        grid_params.addWidget(lbl_speed, 0, 0)

        speed_box = QHBoxLayout()
        self.spin_ac_interval = QSpinBox()
        self.spin_ac_interval.setRange(1, 5000)
        self.spin_ac_interval.setValue(50)
        self.spin_ac_interval.setSuffix(" ms")
        self.spin_ac_interval.valueChanged.connect(self._on_interval_spin_changed)
        speed_box.addWidget(self.spin_ac_interval)

        speed_box.addWidget(QLabel("⇄"))

        self.spin_ac_cps = QDoubleSpinBox()
        self.spin_ac_cps.setRange(0.2, 1000.0)
        self.spin_ac_cps.setValue(20.0)
        self.spin_ac_cps.setDecimals(1)
        self.spin_ac_cps.setSuffix(" CPS")
        self.spin_ac_cps.valueChanged.connect(self._on_cps_spin_changed)
        speed_box.addWidget(self.spin_ac_cps)
        grid_params.addLayout(speed_box, 1, 0)

        # Colonna 2: Pulsante Mouse & Tempo di Pressione (Hold-time)
        lbl_btn = QLabel("Pulsante & Pressione:")
        lbl_btn.setStyleSheet("font-weight: bold;")
        grid_params.addWidget(lbl_btn, 0, 1)

        btn_press_box = QHBoxLayout()
        self.combo_ac_button = QComboBox()
        self.combo_ac_button.addItems([
            "Sinistro (Left Click)",
            "Destro (Right Click)",
            "Centrale (Middle Click)",
            "Laterale Indietro (X1)",
            "Laterale Avanti (X2)"
        ])
        self.combo_ac_button.currentIndexChanged.connect(self._emit_autoclicker_config)
        btn_press_box.addWidget(self.combo_ac_button)

        self.spin_ac_hold = QSpinBox()
        self.spin_ac_hold.setRange(1, 100)
        self.spin_ac_hold.setValue(5)
        self.spin_ac_hold.setPrefix("Hold: ")
        self.spin_ac_hold.setSuffix(" ms")
        self.spin_ac_hold.setToolTip("Tempo di mantenimento premuto del tasto (duty cycle) per corretta registrazione nei giochi")
        self.spin_ac_hold.valueChanged.connect(self._emit_autoclicker_config)
        btn_press_box.addWidget(self.spin_ac_hold)
        grid_params.addLayout(btn_press_box, 1, 1)

        # Colonna 3: Algoritmo Randomizzazione & Jitter
        lbl_jit = QLabel("Randomizzazione & Anti-Cheat:")
        lbl_jit.setStyleSheet("font-weight: bold;")
        grid_params.addWidget(lbl_jit, 0, 2)

        jit_box = QHBoxLayout()
        self.combo_human_mode = QComboBox()
        self.combo_human_mode.addItems([
            "Gaussiano (Naturale)",
            "Uniforme (+/- Jitter)",
            "Costante (Zero Jitter)"
        ])
        self.combo_human_mode.currentIndexChanged.connect(self._on_human_mode_changed)
        jit_box.addWidget(self.combo_human_mode)

        self.spin_ac_jitter = QSpinBox()
        self.spin_ac_jitter.setRange(0, 500)
        self.spin_ac_jitter.setValue(10)
        self.spin_ac_jitter.setPrefix("± ")
        self.spin_ac_jitter.setSuffix(" ms")
        self.spin_ac_jitter.valueChanged.connect(self._emit_autoclicker_config)
        jit_box.addWidget(self.spin_ac_jitter)
        grid_params.addLayout(jit_box, 1, 2)

        # Colonna 4: Attivazione & Tasto Start/Stop
        lbl_act = QLabel("Modalità & Trigger:")
        lbl_act.setStyleSheet("font-weight: bold;")
        grid_params.addWidget(lbl_act, 0, 3)

        trigger_box = QHBoxLayout()
        self.combo_ac_mode = QComboBox()
        self.combo_ac_mode.addItems(["Toggle (F6)", "Hold (Mantenimento)"])
        self.combo_ac_mode.currentIndexChanged.connect(self._emit_autoclicker_config)
        trigger_box.addWidget(self.combo_ac_mode)

        self.spin_ac_burst = QSpinBox()
        self.spin_ac_burst.setRange(0, 100)
        self.spin_ac_burst.setValue(0)
        self.spin_ac_burst.setPrefix("Raffica: ")
        self.spin_ac_burst.setSpecialValueText("Raffica: No (Max)")
        self.spin_ac_burst.setToolTip("0 = Continuo illimitato, oppure N colpi per raffica (es. 3 colpi)")
        self.spin_ac_burst.valueChanged.connect(self._emit_autoclicker_config)
        trigger_box.addWidget(self.spin_ac_burst)
        grid_params.addLayout(trigger_box, 1, 3)

        ac_layout.addLayout(grid_params)

        # Opzioni aggiuntive + Bottone di azionamento principale
        bottom_ac_bar = QHBoxLayout()
        self.chk_ac_fatigue = QCheckBox("🛡️ Anti-Cheat Bypass: Simula micro-pause naturali e fatica muscolare del dito")
        self.chk_ac_fatigue.setStyleSheet("color: #00FF66; font-size: 12px;")
        self.chk_ac_fatigue.toggled.connect(self._emit_autoclicker_config)
        bottom_ac_bar.addWidget(self.chk_ac_fatigue)

        bottom_ac_bar.addStretch()

        self.btn_toggle_ac = QPushButton("Avvia Autoclicker (F6)")
        self.btn_toggle_ac.setProperty("class", "btn-primary")
        self.btn_toggle_ac.setMinimumHeight(44)
        self.btn_toggle_ac.setMinimumWidth(220)
        self.btn_toggle_ac.clicked.connect(self._toggle_autoclicker_btn)
        bottom_ac_bar.addWidget(self.btn_toggle_ac)

        ac_layout.addLayout(bottom_ac_bar)
        layout.addWidget(ac_card)

        # -------------------------------------------------------------
        # SEZIONE 2: REGISTRATORE ED EDITOR MACRO
        # -------------------------------------------------------------
        rec_card = QFrame()
        rec_card.setProperty("class", "card")
        rec_layout = QVBoxLayout(rec_card)
        rec_layout.setSpacing(12)

        # Header Macro
        rec_header = QHBoxLayout()
        rec_title = QLabel("🎬 Registratore & Editor Macro")
        rec_title.setStyleSheet("font-size: 16px; font-weight: bold;")
        rec_header.addWidget(rec_title)
        rec_header.addStretch()

        rec_header.addWidget(QLabel("Libreria Macro:"))
        self.combo_macro_list = QComboBox()
        self.combo_macro_list.setMinimumWidth(160)
        self.combo_macro_list.currentTextChanged.connect(self._on_selected_macro_changed)
        rec_header.addWidget(self.combo_macro_list)

        self.btn_save_macro = QPushButton("Salva con Nome")
        self.btn_save_macro.setProperty("class", "btn-secondary")
        self.btn_save_macro.clicked.connect(self._on_save_macro_clicked)
        rec_header.addWidget(self.btn_save_macro)

        self.btn_del_macro = QPushButton("Elimina")
        self.btn_del_macro.setProperty("class", "btn-danger")
        self.btn_del_macro.clicked.connect(self._on_delete_macro_clicked)
        rec_header.addWidget(self.btn_del_macro)

        rec_layout.addLayout(rec_header)

        # Barra comandi registrazione
        bar_layout = QHBoxLayout()
        self.chk_record_moves = QCheckBox("Cattura movimenti cursore")
        self.chk_record_moves.setChecked(False)
        bar_layout.addWidget(self.chk_record_moves)

        self.btn_record = QPushButton("● Registra Macro (F9)")
        self.btn_record.setProperty("class", "btn-danger")
        self.btn_record.clicked.connect(self._on_record_btn_clicked)
        bar_layout.addWidget(self.btn_record)

        bar_layout.addStretch()

        # Configurazione Loop
        bar_layout.addWidget(QLabel("Ripeti:"))
        self.spin_loops = QSpinBox()
        self.spin_loops.setRange(1, 1000)
        self.spin_loops.setValue(1)
        self.spin_loops.setSuffix(" volte")
        bar_layout.addWidget(self.spin_loops)

        self.chk_infinite_loop = QCheckBox("Loop Infinito")
        self.chk_infinite_loop.toggled.connect(lambda chk: self.spin_loops.setEnabled(not chk))
        bar_layout.addWidget(self.chk_infinite_loop)

        self.btn_play = QPushButton("▶ Riproduci Macro (F10)")
        self.btn_play.setProperty("class", "btn-primary")
        self.btn_play.clicked.connect(self._on_play_btn_clicked)
        bar_layout.addWidget(self.btn_play)

        rec_layout.addLayout(bar_layout)

        # Tabella Editor Eventi
        self.table_steps = QTableWidget(0, 4)
        self.table_steps.setHorizontalHeaderLabels(["Azione", "Dettaglio", "Ritardo (sec)", "Rimuovi"])
        self.table_steps.horizontalHeader().setSectionResizeMode(0, QHeaderView.ResizeToContents)
        self.table_steps.horizontalHeader().setSectionResizeMode(1, QHeaderView.Stretch)
        self.table_steps.horizontalHeader().setSectionResizeMode(2, QHeaderView.ResizeToContents)
        self.table_steps.horizontalHeader().setSectionResizeMode(3, QHeaderView.ResizeToContents)
        self.table_steps.setSelectionBehavior(QAbstractItemView.SelectRows)
        self.table_steps.cellChanged.connect(self._on_table_cell_changed)
        rec_layout.addWidget(self.table_steps)

        # Pulsanti sotto la tabella
        tbl_footer = QHBoxLayout()
        lbl_hint = QLabel("💡 Fai doppio click sul valore 'Ritardo' per modificarlo a mano.")
        lbl_hint.setStyleSheet("color: #888888; font-size: 11px;")
        tbl_footer.addWidget(lbl_hint)
        tbl_footer.addStretch()

        btn_clear_table = QPushButton("Svuota Sequenza")
        btn_clear_table.setProperty("class", "btn-secondary")
        btn_clear_table.clicked.connect(self._clear_steps)
        tbl_footer.addWidget(btn_clear_table)
        rec_layout.addLayout(tbl_footer)

        layout.addWidget(rec_card)

    # -------------------------------------------------------------
    # GESTIONE AUTOCLICKER
    # -------------------------------------------------------------
    def set_autoclicker_active(self, active: bool) -> None:
        """Aggiorna lo stato visivo dell'autoclicker."""
        if active:
            self.lbl_ac_status.setText("ATTIVO")
            self.lbl_ac_status.setStyleSheet("""
                background-color: #172a1d; color: #00FF66;
                padding: 4px 10px; border-radius: 4px; font-weight: bold; font-size: 11px;
            """)
            self.btn_toggle_ac.setText("Arresta Autoclicker (F6)")
            self.btn_toggle_ac.setProperty("class", "btn-danger")
            self.btn_toggle_ac.setStyleSheet("background-color: #4a2020; color: #ff8888;")
        else:
            self.lbl_ac_status.setText("INATTIVO")
            self.lbl_ac_status.setStyleSheet("""
                background-color: #2b2b2b; color: #888888;
                padding: 4px 10px; border-radius: 4px; font-weight: bold; font-size: 11px;
            """)
            self.btn_toggle_ac.setText("Avvia Autoclicker (F6)")
            self.btn_toggle_ac.setProperty("class", "btn-primary")
            self.btn_toggle_ac.setStyleSheet("")

    def _toggle_autoclicker_btn(self) -> None:
        current_text = self.lbl_ac_status.text()
        new_state = (current_text != "ATTIVO")
        self.autoclicker_toggled.emit(new_state)

    def _apply_preset(self, interval_ms: int, cps: float, jitter_ms: int, human_mode: str, fatigue: bool) -> None:
        self._block_signals = True
        self.spin_ac_interval.setValue(interval_ms)
        self.spin_ac_cps.setValue(cps)
        self.spin_ac_jitter.setValue(jitter_ms)
        mode_idx = 0 if human_mode == "gaussian" else (1 if human_mode == "uniform" else 2)
        self.combo_human_mode.setCurrentIndex(mode_idx)
        self.spin_ac_jitter.setEnabled(human_mode != "none")
        self.chk_ac_fatigue.setChecked(fatigue)
        self._block_signals = False
        self._emit_autoclicker_config()

    def _on_interval_spin_changed(self, value: int) -> None:
        if self._updating_speed or self._block_signals:
            return
        self._updating_speed = True
        cps = 1000.0 / value if value > 0 else 1000.0
        self.spin_ac_cps.setValue(round(cps, 1))
        self._updating_speed = False
        self._emit_autoclicker_config()

    def _on_cps_spin_changed(self, value: float) -> None:
        if self._updating_speed or self._block_signals:
            return
        self._updating_speed = True
        interval = max(1, int(round(1000.0 / value))) if value > 0 else 1
        self.spin_ac_interval.setValue(interval)
        self._updating_speed = False
        self._emit_autoclicker_config()

    def _on_human_mode_changed(self, index: int) -> None:
        self.spin_ac_jitter.setEnabled(index != 2)
        self._emit_autoclicker_config()

    def update_live_cps(self, cps: float) -> None:
        """Aggiorna il contatore live di CPS con stile dinamico."""
        if cps > 0:
            self.lbl_ac_cps.setText(f"{cps:.1f} CPS")
            self.lbl_ac_cps.setStyleSheet("""
                background-color: #172a1d; color: #00FF66;
                padding: 4px 10px; border-radius: 4px; font-weight: bold; font-size: 12px;
                border: 1px solid #00FF66;
            """)
        else:
            self.lbl_ac_cps.setText("0.0 CPS")
            self.lbl_ac_cps.setStyleSheet("""
                background-color: #2b2b2b; color: #888888;
                padding: 4px 10px; border-radius: 4px; font-weight: bold; font-size: 12px;
                border: 1px solid #444444;
            """)

    def set_autoclicker_config(self, cfg: dict) -> None:
        """Aggiorna i campi grafici dai dati di configurazione caricati."""
        self._block_signals = True
        interval = cfg.get("interval_ms", 50)
        self.spin_ac_interval.setValue(interval)
        cps = 1000.0 / interval if interval > 0 else 20.0
        self.spin_ac_cps.setValue(round(cps, 1))

        self.spin_ac_jitter.setValue(cfg.get("random_jitter_ms", 10))
        btn_map_rev = {"left": 0, "right": 1, "middle": 2, "x1": 3, "x2": 4}
        self.combo_ac_button.setCurrentIndex(btn_map_rev.get(cfg.get("button", "left"), 0))

        mode_str = cfg.get("human_mode", "gaussian")
        mode_idx = 0 if mode_str == "gaussian" else (1 if mode_str == "uniform" else 2)
        self.combo_human_mode.setCurrentIndex(mode_idx)
        self.spin_ac_jitter.setEnabled(mode_idx != 2)

        self.spin_ac_hold.setValue(cfg.get("hold_duration_ms", 5))
        self.combo_ac_mode.setCurrentIndex(1 if cfg.get("mode") == "hold" else 0)
        self.spin_ac_burst.setValue(cfg.get("burst_count", 0))
        self.chk_ac_fatigue.setChecked(cfg.get("simulate_fatigue", False))
        self._block_signals = False

    def _emit_autoclicker_config(self) -> None:
        if self._block_signals:
            return
        btn_map = {0: "left", 1: "right", 2: "middle", 3: "x1", 4: "x2"}
        h_modes = {0: "gaussian", 1: "uniform", 2: "none"}
        cfg = {
            "interval_ms": self.spin_ac_interval.value(),
            "randomize": self.combo_human_mode.currentIndex() != 2,
            "random_jitter_ms": self.spin_ac_jitter.value(),
            "button": btn_map.get(self.combo_ac_button.currentIndex(), "left"),
            "mode": "hold" if self.combo_ac_mode.currentIndex() == 1 else "toggle",
            "human_mode": h_modes.get(self.combo_human_mode.currentIndex(), "gaussian"),
            "hold_duration_ms": self.spin_ac_hold.value(),
            "burst_count": self.spin_ac_burst.value(),
            "simulate_fatigue": self.chk_ac_fatigue.isChecked()
        }
        self.autoclicker_config_changed.emit(cfg)

    # -------------------------------------------------------------
    # GESTIONE MACRO
    # -------------------------------------------------------------
    def set_macros_library(self, macros: Dict[str, Any], select_name: Optional[str] = None) -> None:
        """Popola l'elenco delle macro salvate."""
        self._block_signals = True
        self.macros_data = dict(macros)
        self.combo_macro_list.clear()
        self.combo_macro_list.addItems(list(self.macros_data.keys()))
        if select_name and select_name in self.macros_data:
            self.combo_macro_list.setCurrentText(select_name)
        elif self.combo_macro_list.count() > 0:
            self._load_macro_to_table(self.combo_macro_list.currentText())
        self._block_signals = False

    def set_recording_state(self, is_rec: bool) -> None:
        self.is_recording = is_rec
        if is_rec:
            self.btn_record.setText("⏹ Ferma Registrazione (F9)")
            self.btn_record.setStyleSheet("background-color: #cc0000; color: #ffffff; font-weight: bold;")
        else:
            self.btn_record.setText("● Registra Macro (F9)")
            self.btn_record.setStyleSheet("")

    def set_playing_state(self, is_play: bool) -> None:
        self.is_playing = is_play
        if is_play:
            self.btn_play.setText("⏹ Ferma Riproduzione (F10)")
            self.btn_play.setStyleSheet("background-color: #ffaa00; color: #000000; font-weight: bold;")
        else:
            self.btn_play.setText("▶ Riproduci Macro (F10)")
            self.btn_play.setStyleSheet("")

    def append_recorded_step(self, step: Dict[str, Any]) -> None:
        """Aggiunge in tempo reale un evento registrato alla tabella."""
        self.current_steps.append(step)
        self._add_step_row(step, len(self.current_steps) - 1)

    def set_steps(self, steps: List[Dict[str, Any]]) -> None:
        """Sostituisce l'intera sequenza di step."""
        self.current_steps = list(steps)
        self._refresh_table()

    def _refresh_table(self) -> None:
        self._block_signals = True
        self.table_steps.setRowCount(0)
        for i, step in enumerate(self.current_steps):
            self._add_step_row(step, i)
        self._block_signals = False

    def _add_step_row(self, step: Dict[str, Any], row_idx: int) -> None:
        self._block_signals = True
        self.table_steps.insertRow(row_idx)

        stype = step.get("type", "")
        detail = ""
        if "mouse" in stype:
            detail = f"Tasto: {step.get('button', '')} ({step.get('x', '')}, {step.get('y', '')})"
        elif "key" in stype:
            detail = f"Tasto: {step.get('key', '').upper()}"
        elif stype == "mouse_wheel":
            detail = f"Scroll: {step.get('delta', '')}"

        item_type = QTableWidgetItem(stype)
        item_type.setFlags(item_type.flags() & ~Qt.ItemIsEditable)

        item_detail = QTableWidgetItem(detail)
        item_detail.setFlags(item_detail.flags() & ~Qt.ItemIsEditable)

        item_delay = QTableWidgetItem(str(step.get("delay", 0.05)))

        btn_del = QPushButton("✕")
        btn_del.setFixedWidth(30)
        btn_del.setProperty("class", "btn-secondary")
        btn_del.clicked.connect(lambda _, r=row_idx: self._remove_step_row(r))

        self.table_steps.setItem(row_idx, 0, item_type)
        self.table_steps.setItem(row_idx, 1, item_detail)
        self.table_steps.setItem(row_idx, 2, item_delay)
        self.table_steps.setCellWidget(row_idx, 3, btn_del)

        self._block_signals = False

    def _remove_step_row(self, row: int) -> None:
        if 0 <= row < len(self.current_steps):
            self.current_steps.pop(row)
            self._refresh_table()

    def _clear_steps(self) -> None:
        self.current_steps = []
        self._refresh_table()

    def _on_table_cell_changed(self, row: int, col: int) -> None:
        if self._block_signals or col != 2:
            return
        item = self.table_steps.item(row, col)
        if item and 0 <= row < len(self.current_steps):
            try:
                new_delay = float(item.text().strip())
                self.current_steps[row]["delay"] = max(0.001, new_delay)
            except ValueError:
                item.setText(str(self.current_steps[row].get("delay", 0.05)))

    def _on_record_btn_clicked(self) -> None:
        if not self.is_recording:
            self._clear_steps()
            self.set_recording_state(True)
            self.macro_record_started.emit(self.chk_record_moves.isChecked())
        else:
            self.set_recording_state(False)
            self.macro_record_stopped.emit()

    def _on_play_btn_clicked(self) -> None:
        if not self.is_playing:
            if not self.current_steps:
                QMessageBox.warning(self, "Attenzione", "Nessuna sequenza di azioni da riprodurre.")
                return
            loops = -1 if self.chk_infinite_loop.isChecked() else self.spin_loops.value()
            self.set_playing_state(True)
            macro_name = self.combo_macro_list.currentText() or "Sequenza Corrente"
            self.macro_play_started.emit(macro_name, loops)
        else:
            self.set_playing_state(False)
            self.macro_play_stopped.emit()

    def _on_selected_macro_changed(self, name: str) -> None:
        if self._block_signals or not name:
            return
        self._load_macro_to_table(name)

    def _load_macro_to_table(self, name: str) -> None:
        if name in self.macros_data:
            data = self.macros_data[name]
            actions = data.get("actions", [])
            loops = data.get("loop_count", 1)
            self.spin_loops.setValue(max(1, loops))
            self.chk_infinite_loop.setChecked(loops <= 0)
            self.set_steps(actions)

    def _on_save_macro_clicked(self) -> None:
        if not self.current_steps:
            QMessageBox.warning(self, "Attenzione", "Registra o inserisci almeno un'azione prima di salvare.")
            return

        name, ok = QInputDialog.getText(self, "Salva Macro", "Nome identificativo per la macro:")
        if ok and name.strip():
            macro_obj = {
                "name": name.strip(),
                "loop_count": -1 if self.chk_infinite_loop.isChecked() else self.spin_loops.value(),
                "actions": list(self.current_steps)
            }
            self.macro_saved.emit(name.strip(), macro_obj)

    def _on_delete_macro_clicked(self) -> None:
        name = self.combo_macro_list.currentText()
        if not name:
            return
        reply = QMessageBox.question(
            self, "Elimina Macro",
            f"Sei sicuro di voler rimuovere la macro '{name}'?",
            QMessageBox.Yes | QMessageBox.No
        )
        if reply == QMessageBox.Yes:
            self.macro_deleted.emit(name)
