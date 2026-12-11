use crate::engine::mesher_params::MesherParams;

pub fn generate_block_mesh_dict(params: &MesherParams) -> String {
    let v = &params.domain.vertices;
    let c = &params.domain.n_cells;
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
    object      blockMeshDict;
}}
// * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * //

scale   1;

vertices
(
    ({} {} {}) // 0
    ({} {} {}) // 1
    ({} {} {}) // 2
    ({} {} {}) // 3
    ({} {} {}) // 4
    ({} {} {}) // 5
    ({} {} {}) // 6
    ({} {} {}) // 7
);

blocks
(
    hex (0 1 2 3 4 5 6 7) ({} {} {}) simpleGrading (1 1 1)
);

edges
(
);

boundary
(
    
   
    walls
    {{
        type wall;
        faces
        (
            (2 6 5 1)
            (0 3 2 1)
            (0 4 7 3)
            (4 5 6 7)
        );
    }}
    inlet
    {{
        type patch;
        faces
        (
            (3 7 6 2)
        );
    }}
    outlet
    {{
        type patch;
        faces
        (
            (1 5 4 0)
        );
    }}
);
"#,
        v[0][0],
        v[0][1],
        v[0][2],
        v[1][0],
        v[1][1],
        v[1][2],
        v[2][0],
        v[2][1],
        v[2][2],
        v[3][0],
        v[3][1],
        v[3][2],
        v[4][0],
        v[4][1],
        v[4][2],
        v[5][0],
        v[5][1],
        v[5][2],
        v[6][0],
        v[6][1],
        v[6][2],
        v[7][0],
        v[7][1],
        v[7][2],
        c[0],
        c[1],
        c[2]
    )
}
