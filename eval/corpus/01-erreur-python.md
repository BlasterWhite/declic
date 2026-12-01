La cause est que `main.py` utilise `json` à la ligne 12 sans que le module soit importé.

**Correctif :** ajoute l'import en haut de `/home/m/proj/main.py` :

```python
import json
```

Tu peux aussi profiter de la correction pour fermer proprement le fichier à la ligne 12 :

```python
with open("config.json") as f:
    data = json.load(f)
```

**Vérification :** relance le script depuis le dossier du projet. La `NameError` doit disparaître.

```bash
cd /home/m/proj && python3 main.py
```

`config.json` est cherché dans le dossier courant, et non dans celui du script, d'où le `cd`.
