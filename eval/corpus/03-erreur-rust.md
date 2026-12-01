La cause : `first` est une référence vers un élément de `v`, encore utilisée à la ligne 5, alors que `v.push(4)` emprunte `v` en mutable. `push` peut réallouer le vecteur, et `first` pointerait alors vers une mémoire libérée.

**Correctif** : si les éléments sont `Copy` (entiers, par exemple), copie la valeur au lieu de la référencer :

```rust
let first = v[0];
v.push(4);
println!("{first}");
```

Autres options :
- **Type non `Copy`** (`String`, par exemple) : `let first = v[0].clone();`
- **Sans copie** : utilise la référence avant de modifier le vecteur :

```rust
let first = &v[0];
println!("{first}");
v.push(4);
```

**Vérification** : lance `cargo check`. L'erreur E0502 doit disparaître.
