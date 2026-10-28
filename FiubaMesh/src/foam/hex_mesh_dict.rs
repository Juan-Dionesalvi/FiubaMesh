use crate::engine::mesher_params::MesherParams;




pub fn generar_snappy_hex_mesh_dict(params: &MesherParams, stl_filename: &str) -> String {
    let stl_name = stl_filename.trim_end_matches(".stl");
    let emesh_filename = format!("{}.eMesh", stl_name);

    
    let mut regiones = String::new();
    let mut regiones_capas = String::new();
    let mut regiones_geometry = String::new();

    for region in &params.regions {
        let (name, min_level, max_level, n_layers) = region.get_values();

        regiones_geometry.push_str(&format!(
            "            {} {{ name {}; }}\n",
            name, name
        ));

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
        regions
        {{
{}        }}
    }}
}}

castellatedMeshControls
{{
    maxLocalCells {};
    maxGlobalCells {};
    minRefinementCells 0;
    maxLoadUnbalance 0.10;
    nCellsBetweenLevels 2;

    features
    (
        {{
            file "{}";
            level 3;
        }}
    );

    refinementSurfaces
    {{
        {}
        {{
            level (3 3);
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
    allowFreeStandingZoneFaces false;
}}

snapControls
{{
    nSmoothPatch 3;
    tolerance 2.0;
    nSolveIter 300;
    nRelaxIter 9;
    nFeatureSnapIter 10;
    implicitFeatureSnap true;
    explicitFeatureSnap true;
    multiRegionFeatureSnap true;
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
    slipFeatureAngle 15;
    nRelaxIter 9;
    nSmoothSurfaceNormals 3;
    nSmoothNormals 5;
    nSmoothThickness 9;
    maxFaceThicknessRatio 0.5;
    maxThicknessToMedialRatio 0.3;
    minMedianAxisAngle 90;
    nBufferCellsNoExtrude 0;
    nLayerIter 50;
}}

meshQualityControls
{{
    maxNonOrtho 65;
    maxBoundarySkewness 20;
    maxInternalSkewness 4;
    maxConcave 80;
    minVol 1e-30;
    minTetQuality -1;
    minTwist 0.01;
    minDeterminant 0.001;
    minFaceWeight 0.05;
    minVolRatio 0.01;
    nSmoothScale 4;
    errorReduction 0.75;

    relaxed
    {{
        maxNonOrtho 75;
    }}
}}

mergeTolerance 1e-6;

writeFlags
(
    layerFields
);

// ************************************************************************* //
"#,
        // geometry
        stl_filename,stl_filename, stl_name,regiones_geometry,
        // castellatedMeshControls
        max_local, max_global, emesh_filename, stl_name, regiones, resolve_angle,
        loc[0], loc[1], loc[2],
        // addLayersControls
        regiones_capas, exp_ratio, final_thick, min_thick, layer_angle
    )
}
