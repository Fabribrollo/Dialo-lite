#!/bin/sh
umask 077
while true; do
  archivo="/backups/dialo-$(date +%Y%m%d-%H%M).dump"
  if pg_dump -Fc -f "$archivo.tmp"; then
    mv "$archivo.tmp" "$archivo"
    find /backups -name 'dialo-*.dump' -mtime +7 -delete
  else
    rm -f "$archivo.tmp"
    echo "No se pudo hacer el backup"
  fi
  sleep 86400
done
