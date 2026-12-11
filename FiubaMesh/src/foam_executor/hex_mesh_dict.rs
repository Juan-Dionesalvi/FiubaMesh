use crate::engine::mesher_params::MesherParams;

pub fn generate_snappy_hex_mesh_dict(params: &MesherParams, stl_filename: &str) -> String {
    let stl_name = stl_filename.trim_end_matches(".stl");
    let emesh_filename = format!("{}.eMesh", stl_name);

    let mut regiones = String::new();
    let mut regiones_capas = String::new();
    let mut regiones_geometry = String::new();

    for region in &params.regions {
        let name = region.get_name();
        let min_level = region.get_min_level();
        let max_level = region.get_max_level();
        let n_layers = region.get_n_layers();

        regiones_geometry.push_str(&format!("            {} {{ name {}; }}\n", name, name));

        //Regiones
        regiones.push_str(&format!(
            "            {} {{ level ({} {}); }}\n",
            name, max_level, min_level
        ));

        // Cantidad de capas por región
        regiones_capas.push_str(&format!(
            "        \"{}\" {{ nSurfaceLayers {}; }}\n",
            name, n_layers
        ));
    }

    let loc = params.castellated.get_inside_point();
    let max_local = params.castellated.get_max_local_cells();
    let max_global = params.castellated.get_max_global_cells();
    let n_cells_between_levels = params.castellated.get_n_cells_between_levels();
    let resolve_angle = params.castellated.get_resolve_feature_angle();
    let features_level = params.castellated.get_features_level();
    let refinement_surfaces_min_level = params.castellated.get_refinement_surfaces_min_level();
    let refinement_surfaces_max_level = params.castellated.get_refinement_surfaces_max_level();

    let exp_ratio = params.layers.get_expansion_ratio();
    let final_thick = params.layers.get_final_layer_thickness();
    let min_thick = params.layers.get_min_thickness();
    let layer_angle = params.layers.get_feature_angle();
    let slip_feature_angle = params.layers.get_slip_feature_angle();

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
    nCellsBetweenLevels {};

    features
    (
        {{
            file "{}";
            level {};
        }}
    );

    refinementSurfaces
    {{
        {}
        {{
            level ({} {});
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
    nSmoothPatch 5;
    tolerance 2.0;
    nSolveIter 300;
    nRelaxIter 9;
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
    slipFeatureAngle {};
    nRelaxIter 9;
    nSmoothSurfaceNormals 15;
    nSmoothNormals 10;
    nSmoothThickness 10;
    maxFaceThicknessRatio 0.5;
    maxThicknessToMedialRatio 0.3;
    minMedianAxisAngle 90;
    nBufferCellsNoExtrude 0;
    nLayerIter 50;
}}

meshQualityControls
{{
    maxNonOrtho 80;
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
        maxNonOrtho 85;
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
        stl_filename,
        stl_filename,
        stl_name,
        regiones_geometry,
        // castellatedMeshControls
        max_local,
        max_global,
        n_cells_between_levels,
        emesh_filename,
        features_level,
        stl_name,
        refinement_surfaces_max_level,
        refinement_surfaces_min_level,
        regiones,
        resolve_angle,
        loc[0],
        loc[1],
        loc[2],
        // addLayersControls
        regiones_capas,
        exp_ratio,
        final_thick,
        min_thick,
        layer_angle,
        slip_feature_angle
    )
}
