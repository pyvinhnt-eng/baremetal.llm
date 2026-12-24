# Copied by build.sh into mesa/src/freedreno/offline/.
executable(
  'adreno-offline',
  'adreno_offline.c',
  include_directories : [inc_freedreno, inc_include, inc_src],
  link_with : [libfreedreno_ir3, libfreedreno_common],
  dependencies : [idep_vtn, idep_nir, idep_mesautil],
  build_by_default : false,
)
