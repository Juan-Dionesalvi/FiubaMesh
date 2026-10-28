use crate::engine::mesher_params::MesherParams;



pub fn generar_surface_features_dict(params: &MesherParams,stl_file: &str) -> String {

    let angle = params.included_angle;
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
    object      surfaceFeaturesDict;
}}
// * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * //

surfaces
(
    "{}"
);

// 2. Parámetros globales de extracción
includedAngle       {};
trimFeatures
{{
    // Remove features with fewer than the specified number of edges
    minElem         10;
    }}

// ************************************************************************* //
"#,
        stl_file,
        angle
    )

}