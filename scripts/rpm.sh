#!/usr/bin/env bash
# Construit le RPM de Déclic dans target/rpm/ (réutilise la compilation de target/).
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^Version: *//p' packaging/declic.spec)
TOP="$PWD/target/rpm"
mkdir -p "$TOP"/{SOURCES,SPECS,BUILD,RPMS,SRPMS}
tar --exclude=./target --exclude=./eval/target --exclude=./.git --transform "s,^\.,declic-$VERSION," \
    -czf "$TOP/SOURCES/declic-$VERSION.tar.gz" .
# --nodeps : Rust installé par rustup n'est pas un paquet RPM.
rpmbuild -bb --nodeps packaging/declic.spec \
    --define "_topdir $TOP" \
    --define "declic_target $PWD/target"
find "$TOP/RPMS" -name '*.rpm' -print
