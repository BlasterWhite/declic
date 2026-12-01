| Critère | TCP | UDP |
|---|---|---|
| **Connexion** | Orienté connexion (établissement en 3 temps : SYN, SYN-ACK, ACK) | Sans connexion |
| **Fiabilité** | Fiable : accusés de réception, retransmission des segments perdus, somme de contrôle | Non fiable : ni accusé de réception ni retransmission. La somme de contrôle détecte les erreurs (facultative en IPv4, obligatoire en général en IPv6) |
| **Ordre** | Garanti grâce aux numéros de séquence | Non garanti : les datagrammes peuvent arriver dans le désordre ou être dupliqués |
| **Contrôle de flux et de congestion** | Oui (fenêtre glissante, démarrage lent, etc.) | Non, à gérer par l'application si nécessaire |
| **Format des données** | Flux d'octets, sans frontières de messages | Datagrammes, frontières de messages préservées |
| **En-tête** | 20 à 60 octets | 8 octets (port source, port destination, longueur, somme de contrôle) |
| **Diffusion** | Point à point uniquement | Unicast, multicast et broadcast (ce dernier en IPv4) |
| **Surcoût et latence** | Plus élevés. Une perte bloque la livraison des données suivantes (*head-of-line blocking*) | Faibles |
| **Usages typiques** | Web (HTTP/1.1 et HTTP/2), e-mail (SMTP, IMAP), SSH, transfert de fichiers (FTP) | DNS, DHCP, VoIP, streaming en direct, jeux en ligne, QUIC (HTTP/3) |

**En bref :** TCP privilégie l'intégrité et l'ordre des données, tandis qu'UDP privilégie la faible latence et la simplicité. Un protocole bâti sur UDP peut ajouter sa propre fiabilité, comme le fait QUIC. DNS utilise aussi TCP, notamment pour les réponses trop volumineuses et les transferts de zone.
