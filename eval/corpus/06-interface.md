Importez le fichier avec NetworkManager (`nmcli`), qui gère WireGuard nativement :

```bash
sudo nmcli connection import type wireguard file /chemin/vers/wg0.conf
```

- Le nom du fichier sans `.conf` devient le nom de l'interface. Il doit être valide : 15 caractères maximum, sans espaces (par exemple `wg0.conf`).
- La connexion s'active généralement dès l'import. Ensuite, pour la gérer :

```bash
nmcli connection up wg0
nmcli connection down wg0
nmcli connection modify wg0 connection.autoconnect no   # pas de connexion automatique
```

**Par l'interface** (Paramètres > Réseau > VPN) : cliquez sur **[+]**, puis sur **« Importer depuis un fichier… »** et choisissez votre `.conf`. Si votre version ne propose pas cette option ou refuse le fichier, utilisez la commande ci-dessus.

**Vérification :**

```bash
nmcli connection show --active
ip addr show wg0
sudo wg show    # nécessite wireguard-tools : sudo dnf install wireguard-tools
```

Dans `sudo wg show`, une ligne `latest handshake` indique que le tunnel communique avec le serveur. Si elle n'apparaît pas, générez du trafic à travers le VPN, puis vérifiez à nouveau.
