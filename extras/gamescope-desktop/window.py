# SPDX-License-Identifier: MIT
import os
import queue
import threading
import platform

try:
    from PyQt6.QtCore import Qt, QTimer, QUrl, QSize, QRectF
    from PyQt6.QtGui import QPainter, QIcon, QColor, QDesktopServices
    from PyQt6.QtSvg import QSvgRenderer
    from PyQt6.QtWidgets import (QApplication, QWidget, QLabel, QPushButton, QCheckBox,
        QVBoxLayout, QHBoxLayout, QGridLayout, QComboBox, QMessageBox, QDialog, QPlainTextEdit)
    NOPEN = Qt.PenStyle.NoPen
    SMOOTH = QPainter.RenderHint.Antialiasing
    BUTTON = QMessageBox.StandardButton
    PLAIN = Qt.TextFormat.PlainText
except ImportError:
    from PyQt5.QtCore import Qt, QTimer, QUrl, QSize, QRectF
    from PyQt5.QtGui import QPainter, QIcon, QColor, QDesktopServices
    from PyQt5.QtSvg import QSvgRenderer
    from PyQt5.QtWidgets import (QApplication, QWidget, QLabel, QPushButton, QCheckBox,
        QVBoxLayout, QHBoxLayout, QGridLayout, QComboBox, QMessageBox, QDialog, QPlainTextEdit)
    NOPEN = Qt.NoPen
    SMOOTH = QPainter.Antialiasing
    BUTTON = QMessageBox
    PLAIN = Qt.PlainText

from session import Settings, Session, STATE, HERE, Problem, steam_state, safe_steam, MODES, BACKENDS, exclusive
import desktops
import diagnostics

STYLE = """
QWidget { color: #f5f4f3; background-color: #171b25; font-size: 14px; }
QLabel { background: transparent; }
QLabel#title { font-size: 29px; font-weight: bold; letter-spacing: -1px; }
QLabel#eyebrow { font-size: 11px; font-weight: bold; letter-spacing: 2px; color: #ffb483; }
QLabel#caption { color: #ced2df; font-size: 13px; }
QLabel#label { color: #b5bfd2; font-size: 13px; font-weight: 600; }
QLabel#state { color: #bfc7d8; font-size: 13px; }
QLabel#hint { color: #aab4c9; font-size: 12px; }
QLabel#error { color: #ff9e8e; }
QPushButton, QComboBox, QPlainTextEdit { background: #252b3a; border-radius: 9px;
    border: 1px solid #394051; padding: 10px 12px; }
QPushButton { font-weight: 600; min-height: 19px; }
QComboBox:focus, QPushButton:focus, QComboBox:hover, QPushButton:hover { border-color: #ffb17a; }
QPushButton:hover { background: #303749; }
QPushButton:pressed { background: #151924; }
QPushButton:disabled, QComboBox:disabled { color: #8c97aa; }
QComboBox::drop-down { width: 32px; border: none; }
QComboBox::down-arrow { image: url("@down"); width: 14px; height: 9px; }
QComboBox QAbstractItemView { background: #252b3a; color:#f8f7f7; selection-background-color:#784538; }
QPushButton#primary { color: #261d1b; background: #ffa577; border: 1px solid #ffba93;
    font-size: 16px; font-weight: bold; min-height: 28px; border-radius: 11px; }
QPushButton#primary:hover { background: #ffbf91; }
QPushButton#primary:pressed { background: #fa925e; }
QPushButton#primary:focus { border: 2px solid #fff6e6; }
QPushButton#primary:disabled { color: #bcc4cf; background: #373c48; border: 1px solid #4a5260; }
QWidget#rule { background: #343947; }
QPlainTextEdit { font-family: monospace; font-size: 13px; }
"""


def screen_mode(screen):
    if not screen:
        return None
    ratio = screen.devicePixelRatio()
    size = screen.size()
    return round(size.width() * ratio), round(size.height() * ratio), round(screen.refreshRate())


def label(text, name=''):
    obj = QLabel()
    obj.setTextFormat(PLAIN)
    obj.setText(text)
    obj.setObjectName(name)
    return obj


def row(*widgets):
    layout = QHBoxLayout()
    layout.setSpacing(12)
    for widget in widgets:
        layout.addWidget(widget, 1)
    return layout


def modal(dialog):
    return dialog.exec() if hasattr(dialog, 'exec') else dialog.exec_()


class Horizon(QWidget):
    def __init__(self):
        super().__init__()
        self.setFixedHeight(148)
        self.art = QSvgRenderer(str(HERE/'horizon.svg'))
        box = QVBoxLayout(self)
        box.setContentsMargins(26, 24, 10, 20)
        box.setSpacing(4)
        box.addStretch()
        box.addWidget(label('STEAM   /   FULLSCREEN', 'eyebrow'))
        box.addWidget(label('Gamescope Desktop', 'title'))
        host = os.getenv('XDG_CURRENT_DESKTOP') or 'Desktop'
        system = 'Wayland' if os.environ.get('WAYLAND_DISPLAY') else 'X11'
        box.addWidget(label(f'{host.split(":")[0][:20]}   ·   {system}   ·   {platform.release()[:32]}', 'caption'))
        box.addStretch()

    def paintEvent(self, event):
        painter = QPainter(self)
        self.art.render(painter, QRectF(self.rect()))
        painter.end()


class Toggle(QCheckBox):
    def __init__(self, caption, enabled, hint):
        super().__init__(caption)
        self.setChecked(enabled)
        self.setToolTip(hint)
        self.setAccessibleName(caption)
        self.setMinimumHeight(38)

    def hitButton(self, point):
        return self.rect().contains(point)

    def sizeHint(self):
        return QSize(self.fontMetrics().horizontalAdvance(self.text()) + 66, 38)

    def paintEvent(self, event):
        p = QPainter(self)
        p.setRenderHint(SMOOTH)
        if not self.isEnabled():
            p.setOpacity(0.55)
        top = (self.height() - 22) // 2
        p.setPen(NOPEN)
        p.setBrush(QColor('#ffa577' if self.isChecked() else '#444c61'))
        p.drawRoundedRect(2, top, 39, 22, 11, 11)
        p.setBrush(QColor('#241f23' if self.isChecked() else '#e1e6f2'))
        p.drawEllipse(22 if self.isChecked() else 5, top + 3, 16, 16)
        p.setPen(QColor('#ffbd90' if self.hasFocus() else '#f2f4f8'))
        p.drawText(53, (self.height()+self.fontMetrics().ascent()-self.fontMetrics().descent())//2,
                   self.text())
        if self.hasFocus():
            p.drawLine(53, self.height()-5, 53+self.fontMetrics().horizontalAdvance(self.text()), self.height()-5)
        p.end()


class Window(QWidget):
    def __init__(self, config):
        super().__init__()
        self.setStyleSheet(STYLE.replace("@down", (HERE/"down.svg").as_posix()))
        self.setWindowTitle('Gamescope Desktop')
        self.setWindowIcon(QIcon(str(HERE/'icon.svg')))
        self.setMinimumWidth(578)
        self.resize(620, 554)
        self.busy = False
        self.events = queue.SimpleQueue()
        self.timer = QTimer(self)
        self.timer.timeout.connect(self.tick)
        self.timer.start(120)
        base = QVBoxLayout(self)
        base.setContentsMargins(0, 0, 0, 0)
        base.setSpacing(0)
        base.addWidget(Horizon())
        box = QVBoxLayout()
        box.setContentsMargins(26, 20, 26, 22)
        box.setSpacing(10)
        base.addLayout(box)
        self.mode, self.backend = QComboBox(), QComboBox()
        self.mode.setAccessibleName('Game and output resolution')
        self.backend.setAccessibleName('Nested backend')
        for code, dims in MODES.items():
            title = f'{dims[0]} × {dims[1]}   ·   {dims[2]} Hz' if dims else 'Match current display'
            self.mode.addItem(title, code)
        for key, text in zip(BACKENDS, ['Automatic', 'Wayland', 'SDL']):
            self.backend.addItem(text, key)
        self.mode.setCurrentIndex(self.mode.findData(config.mode))
        self.backend.setCurrentIndex(self.backend.findData(config.backend))
        box.addLayout(row(label('Resolution and refresh', 'label'), label('Desktop backend', 'label')))
        box.addLayout(row(self.mode, self.backend))
        switches = QGridLayout()
        switches.setHorizontalSpacing(12)
        switches.setVerticalSpacing(0)
        switches.setColumnStretch(0, 1)
        switches.setColumnStretch(1, 1)
        self.hdr = Toggle('HDR output', config.hdr, 'Request HDR from Gamescope. Check your display and game separately.')
        self.vrr = Toggle('Variable refresh', config.vrr, 'Request adaptive sync. The host compositor drives the monitor.')
        self.cursor_grab = Toggle('Force cursor grab', config.grab, 'Use relative mouse mode. Keyboard grab stays off.')
        self.restore = Toggle('Reopen desktop Steam', config.restore, 'Only reopen Steam if it was running before launch.')
        self.inputs = [self.mode, self.backend, self.hdr, self.vrr, self.cursor_grab, self.restore]
        for i, switch in enumerate(self.inputs[2:]):
            switches.addWidget(switch, i // 2, i % 2)
        box.addLayout(switches)
        rule = QWidget()
        rule.setObjectName('rule')
        rule.setFixedHeight(1)
        box.addWidget(rule)
        box.addSpacing(2)
        self.state = label('Exit Steam to return. Your desktop stays open.', 'state')
        self.state.setWordWrap(True)
        self.state.setMinimumHeight(22)
        box.addWidget(self.state)
        self.play = QPushButton('Launch fullscreen')
        self.play.setObjectName('primary')
        self.play.clicked.connect(self.start)
        box.addWidget(self.play)
        self.switcher = QPushButton('Switch desktop…')
        self.switcher.clicked.connect(self.desktops)
        self.inspect = QPushButton('Diagnostics')
        self.inspect.clicked.connect(self.check)
        logs = QPushButton('Open logs')
        logs.clicked.connect(self.logs)
        box.addLayout(row(self.switcher, self.inspect, logs))
        box.addWidget(label('HDR and VRR are requests. Verify both in-game and on the display.', 'hint'))

    def tell(self, message, error=False):
        self.state.setText(message)
        self.state.setObjectName('error' if error else 'state')
        self.state.style().unpolish(self.state)
        self.state.style().polish(self.state)

    def values(self):
        return Settings(self.mode.currentData(), self.backend.currentData(),
                        self.hdr.isChecked(), self.vrr.isChecked(),
                        self.cursor_grab.isChecked(), self.restore.isChecked())

    def screen(self):
        handle = self.windowHandle()
        return screen_mode(handle.screen() if handle else QApplication.primaryScreen())

    def lock(self, busy):
        self.busy = busy
        for item in self.inputs + [self.switcher]:
            item.setEnabled(not busy)
        self.play.setEnabled(True)
        self.play.setText('Return to desktop' if busy else 'Launch fullscreen')

    def start(self):
        if self.busy:
            self.stop.set()
            self.play.setEnabled(False)
            self.tell('Requesting a graceful exit. Confirm any open Steam prompts.')
            return
        try:
            with exclusive(STATE):
                before = steam_state()
                safe_steam(before)
            config = self.values()
            if before.main:
                answer = QMessageBox.question(self, 'Restart Steam?',
                    'Steam is running. Finish any game and let cloud saves sync first.\n\n'
                    'Ask Steam to exit, then reopen it inside Gamescope?',
                    BUTTON.Yes | BUTTON.Cancel, BUTTON.Cancel)
                if answer != BUTTON.Yes:
                    return
            config.save()
        except (Problem, OSError) as exc:
            self.tell(str(exc), True)
            return
        self.stop = threading.Event()
        self.lock(True)
        screen = self.screen()

        def run():
            session = Session(lambda line: self.events.put(('note', line)), self.stop)
            try:
                self.events.put(('done', session.run(config, screen, before.main)))
            except Exception as exc:
                self.events.put(('failed', str(exc)))
        threading.Thread(target=run, daemon=True).start()

    def tick(self):
        while True:
            try:
                kind, text = self.events.get_nowait()
            except queue.Empty:
                return
            if kind == 'diagnostics':
                self.inspect.setEnabled(True)
                self.inspect.setText('Diagnostics')
                self.show_report(text)
                continue
            if kind != 'note':
                self.lock(False)
                if self.isMinimized():
                    self.showNormal()
            self.tell(text, kind == 'failed')

    def check(self):
        config, screen = self.values(), self.screen()
        self.inspect.setText('Checking…')
        self.inspect.setEnabled(False)

        def run():
            try:
                text = diagnostics.summary(config, screen)
                path = diagnostics.save(text)
                text += '\n\nSaved locally\n' + str(path)
            except Exception as exc:
                text = str(exc)
            self.events.put(('diagnostics', text))
        threading.Thread(target=run, daemon=True).start()

    def show_report(self, text):
        dialog = QDialog(self)
        dialog.setWindowTitle('Display and session diagnostics')
        dialog.resize(650, 525)
        layout = QVBoxLayout(dialog)
        area = QPlainTextEdit()
        area.setReadOnly(True)
        area.setPlainText(text)
        layout.addWidget(area)
        close = QPushButton('Close')
        close.clicked.connect(dialog.accept)
        layout.addWidget(close)
        modal(dialog)

    def desktops(self):
        try:
            with exclusive(STATE):
                options = desktops.choices()
            found = desktops.inventory()
            names = [v for k, v in found.items() if 'gamescope' not in k.lower()]
            dialog = QDialog(self)
            dialog.setWindowTitle('Switch desktop')
            dialog.setMinimumWidth(476)
            layout = QVBoxLayout(dialog)
            layout.setContentsMargins(22, 22, 22, 22)
            layout.setSpacing(14)
            layout.addWidget(label('Installed desktops', 'label'))
            listed = label('  ·  '.join(names) if names else 'No login entries found.')
            listed.setWordWrap(True)
            layout.addWidget(listed)
            box = QComboBox()
            if options:
                box.addItems([o.label for o in options])
                layout.addWidget(box)
                text = ('Lock the current session and switch. Your apps stay open. '
                        'The login manager decides which new sessions you can start.')
            else:
                text = ('No other running desktop or supported login chooser was found. '
                        'Your session will stay open. You can use the desktop’s login controls after saving work.')
            hint = label(text, 'caption')
            hint.setWordWrap(True)
            layout.addWidget(hint)
            cancel, go = QPushButton('Cancel'), QPushButton('Lock and switch')
            cancel.clicked.connect(dialog.reject)
            go.clicked.connect(dialog.accept)
            go.setEnabled(bool(options))
            layout.addLayout(row(cancel, go))
            if modal(dialog) and options:
                with exclusive(STATE):
                    desktops.switch(options[box.currentIndex()])
        except (Problem, OSError) as exc:
            self.tell(str(exc), True)

    def logs(self):
        try:
            STATE.mkdir(mode=0o700, parents=True, exist_ok=True)
            if not QDesktopServices.openUrl(QUrl.fromLocalFile(str(STATE))):
                self.tell(f'Logs are in {STATE}')
        except OSError as exc:
            self.tell(str(exc), True)

    def closeEvent(self, event):
        if self.busy:
            event.ignore()
            self.showMinimized()
        else:
            event.accept()
