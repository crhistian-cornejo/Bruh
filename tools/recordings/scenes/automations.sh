#!/bin/sh
python3 - "$1/casa/automatizaciones.json" <<'P'
import json, sys, time
e = dict(client="claude", model="claude-opus-5-6", effort="high")
def una(i, nombre, encargo, cuando, **k): return dict(id=f"a{i}", name=nombre, prompt=encargo, project="", engine=e, when=cuando, on=True, since=time.time() - 9e5, last=time.time() - 4e4, outcome="Todo en orden.", **k)
def dia(h, m, *d): return {"daily": dict(hour=h, minute=m, days=list(d))}
json.dump([una(1, "Resumen de la mañana", "Resume lo urgente del correo y la agenda", dia(8, 30, 0, 1, 2, 3, 4)), una(2, "Pruebas de la noche", "Corre las pruebas y arregla lo que falle", dia(23, 0)),
    una(3, "Dependencias", "Actualiza las dependencias y abre un pull request", dia(10, 0, 0)), una(4, "Repaso de la semana", "Cuenta qué se hizo y qué queda", dia(17, 0, 4))], open(sys.argv[1], "w"))
P
