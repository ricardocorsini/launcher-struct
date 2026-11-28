"""Confere a janela real e encerra somente a árvore de processos iniciada pelo teste."""
import json
import os
from pathlib import Path
import subprocess
import sys
from zipfile import ZipFile

import psutil

sys.path.insert(0, str(Path(os.environ["WBS_FIXTURE"]).resolve().parents[1]))
from desktop_package import LinuxWindow, WindowsWindow, until

pid, executable, lesson = sys.argv[1:]
process = psutil.Process(int(pid))
ui = WindowsWindow() if os.name == "nt" else LinuxWindow()
try:
    ui.click("Abrir biblioteca")
    until(lambda: ui.find("Novo quadro"), "biblioteca aberta pelo Launcher")
    subprocess.Popen([executable, lesson]).wait(timeout=30)
    with ZipFile(lesson) as file:
        title = json.loads(file.read("board.json"))["board"]["title"]
    until(lambda: ui.title() == title, "título da aula salva")
finally:
    children = process.children(recursive=True)
    for child in reversed(children):
        try:
            child.kill()
        except psutil.NoSuchProcess:
            pass
    if process.is_running():
        process.kill()
    psutil.wait_procs(children + [process], timeout=10)
