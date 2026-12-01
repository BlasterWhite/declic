L'insertion échoue parce qu'une ligne avec `email = alice@example.com` existe déjà (contrainte `users_email_key`) ; pour un upsert, utilise `ON CONFLICT`.

**Correctif** (les colonnes autres que `email` sont des exemples, `name` est à adapter à ta table) :

```sql
INSERT INTO users (email, name)
VALUES ('alice@example.com', 'Alice')
ON CONFLICT (email)
DO UPDATE SET name = EXCLUDED.name
RETURNING *;
```

- `ON CONFLICT (email)` cible l'index unique sur `email`.
- `EXCLUDED` désigne la ligne que tu essayais d'insérer.
- Seules les colonnes listées dans `SET` sont modifiées.
- Pour ignorer le doublon sans rien mettre à jour, utilise `ON CONFLICT (email) DO NOTHING`. Dans ce cas, `RETURNING` ne renvoie aucune ligne pour le doublon.
- Si un même `INSERT` contient deux fois le même email, `DO UPDATE` échoue. Il faut alors dédoublonner les données avant l'insertion.

**Vérification :** exécute la requête deux fois en changeant `name` la seconde fois. Aucune erreur 23505 ne doit apparaître sur `email`. Ensuite, cette requête doit renvoyer une seule ligne, avec le nouveau nom :

```sql
SELECT * FROM users WHERE email = 'alice@example.com';
```
