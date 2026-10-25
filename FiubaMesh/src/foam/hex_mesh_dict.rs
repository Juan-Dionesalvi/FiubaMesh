use crate::engine::mesher_params::MesherParams;




pub fn generar_snappy_hex_mesh_dict(params: &MesherParams, stl_filename: &str) -> String {
    let stl_name = stl_filename.trim_end_matches(".stl");
    let emesh_filename = format!("{}.eMesh", stl_name);

    
    let mut regiones = String::new();
    let mut regiones_capas = String::new();
    

    for region in &params.regions {
        let (name, min_level, max_level, n_layers) = region.get_values();
        //Regiones
        regiones.push_str(&format!(
            "            {} {{ level ({} {}); }}\n",
            name, min_level, max_level
        ));
        
        // Cantidad de capas por región
        regiones_capas.push_str(&format!(
            "        \"{}\" {{ nSurfaceLayers {}; }}\n",
            name, n_layers
        ));
    }

    let (loc,max_local,max_global,resolve_angle)=params.castellated.get_values();
    
    
    let (exp_ratio, final_thick, min_thick, layer_angle) = params.layers.get_values();
    

    
    format!(
r#"/*--------------------------------*- C++ -*----------------------------------*\
| =========                 |                                                 |
| \\      /  F ield         | OpenFOAM: The Open Source CFD Toolbox           |
|  \\    /   O peration     | Version:  14                                    |
|   \\  /    A nd           | Web:      www.OpenFOAM.org                      |
|    \\/     M anipulation  |                                                 |
\*---------------------------------------------------------------------------*/
FoamFile
{{
    version     2.0;
    format      ascii;
    class       dictionary;
    object      snappyHexMeshDict;
}}
// * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * //

castellatedMesh true;
snap            true;
addLayers       true;

geometry
{{
    {}
    {{
        type triSurfaceMesh;
        file "{}";
        name {};
    }}
}}

castellatedMeshControls
{{
    maxLocalCells {};
    maxGlobalCells {};
    minRefinementCells 10;
    maxLoadUnbalance 0.10;
    nCellsBetweenLevels 3;

    features
    (
        {{
            file "{}";
            level 1;
        }}
    );

    refinementSurfaces
    {{
        {}
        {{
            level (2 2);
            regions
            {{
{}            }}
        }}
    }}

    resolveFeatureAngle {};

    refinementRegions
    {{
    }}

    locationInMesh ({} {} {});
    allowFreeStandingZoneFaces true;
}}

snapControls
{{
    nSmoothPatch 3;
    tolerance 2.0;
    nSolveIter 30;
    nRelaxIter 5;
    nFeatureSnapIter 10;
    implicitFeatureSnap false;
    explicitFeatureSnap true;
    multiRegionFeatureSnap false;
}}

addLayersControls
{{
    relativeSizes false;

    layers
    {{
{}    }}

    expansionRatio {};
    finalLayerThickness {};
    minThickness {};
    nGrow 0;

    featureAngle {};
    slipFeatureAngle 30;
    nRelaxIter 3;
    nSmoothSurfaceNormals 1;
    nSmoothNormals 3;
    nSmoothThickness 10;
    maxFaceThicknessRatio 0.5;
    maxThicknessToMedialRatio 0.3;
    minMedianAxisAngle 90;
    nBufferCellsNoExtrude 0;
    nLayerIter 50;
}}

meshQualityControls
{{
    #include "meshQualityDict"
}}

mergeTolerance 1e-6;

// ************************************************************************* //
"#,
        // geometry
        stl_filename,stl_filename, stl_name,
        // castellatedMeshControls
        max_local, max_global, emesh_filename, stl_name, regiones, resolve_angle,
        loc[0], loc[1], loc[2],
        // addLayersControls
        regiones_capas, exp_ratio, final_thick, min_thick, layer_angle
    )
}
