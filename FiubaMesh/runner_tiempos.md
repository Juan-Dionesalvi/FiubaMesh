level (2 2);
            regions
            {
            nucleo { level (4 5); }
            pala1 { level (4 5); }
            pala2 { level (4 5); }
            }
writeFormat     ascii;


mpirun -np 8 --use-hwthread-cpus -mca orte_base_help_aggregate 0 snappyHexMesh -overwrite -parallel...
Mallado finalizado exitosamente. Logs guardados.
✅ snappyHexMesh terminó en 202.13 segundos.(3.368 mins)
✅ Tiempo total de ejecución: 237.74 segundos.(3.9 mins)

Ejecutando mpirun -np 4 --use-hwthread-cpus -mca orte_base_help_aggregate 0 snappyHexMesh -overwrite -parallel...
Mallado finalizado exitosamente. Logs guardados.
✅ snappyHexMesh terminó en 184.11 segundos.(3.06 mins)
✅ Tiempo total de ejecución: 216.65 segundos.(3.6 mins)

Ejecutando mpirun -np 2 --use-hwthread-cpus -mca orte_base_help_aggregate 0 snappyHexMesh -overwrite -parallel...
Mallado finalizado exitosamente. Logs guardados.
✅ snappyHexMesh terminó en 388.84 segundos.(6.48 mins)
✅ Tiempo total de ejecución: 428.32 segundos.(7.13 mins)

Ejecutando snappyHexMesh -overwrite...
Mallado finalizado exitosamente. Logs guardados.
✅ snappyHexMesh terminó en 468.70 segundos.(7.8 mins)
✅ Tiempo total de ejecución: 491.45 segundos.(8.19 mins)

writeFormat     binary;
ejecutando openFOAM con esta configuracion hace que snappyhexmesh escriba los resultados en binario, despues el reconstructPar 
convierte estos resultados a ascii.

Ejecutando mpirun -np 8 --use-hwthread-cpus -mca orte_base_help_aggregate 0 snappyHexMesh -overwrite -parallel...
Mallado finalizado exitosamente. Logs guardados.
✅ snappyHexMesh terminó en 235.02 segundos.(3.9 mins)
✅ Tiempo total de ejecución: 263.92 segundos.(4.39 mins)