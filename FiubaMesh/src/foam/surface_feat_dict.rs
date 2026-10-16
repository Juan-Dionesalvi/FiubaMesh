use crate::engine::mesher_params::MesherParams;
use crate::engine::leyer_params::LayerParams;
use crate::engine::region_params::RegionParams;


pub fn generar_surface_features_dict(params: &MesherParams,stl_file: &str) -> String {

    let angle = params.feature_angle;
    format!(
r#"/*--------------------------------*- C++ -*----------------------------------*\
  =========                 |
  \\      /  F ield         | OpenFOAM: The Open Source CFD Toolbox
   \\    /   O peration     | Website:  https://openfoam.org
    \\  /    A nd           |
     \\/     M anipulation  |
\*---------------------------------------------------------------------------*/
FoamFile
{
    version     2.0;
    format      ascii;
    class       dictionary;
    object      surfaceFeaturesDict;
}
// * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * //


{}
{{
    extractionMethod    extractFromSurface;
    includedAngle       {};
}}

// ************************************************************************* //"#,
        stl_file,
        angle
    )

}