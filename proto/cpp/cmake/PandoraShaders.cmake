# pandora_compile_shaders(<cible> <dossier shaders> <dossier sortie>)
# Compile chaque shader GLSL 4.60 (*.vert *.frag *.comp) du dossier en SPIR-V avec glslc du SDK Vulkan,
# a la compilation. Decouverte par GLOB_RECURSE ... CONFIGURE_DEPENDS : ajouter un shader suffit.
function(pandora_compile_shaders target shader_dir out_dir)
  file(GLOB_RECURSE shaders CONFIGURE_DEPENDS
    "${shader_dir}/*.vert" "${shader_dir}/*.frag" "${shader_dir}/*.comp" "${shader_dir}/*.glsl")
  file(GLOB_RECURSE includes CONFIGURE_DEPENDS "${shader_dir}/*.glsl")
  set(spv_files "")
  foreach(src IN LISTS shaders)
    if(src MATCHES "\.glsl$")
      continue()  # fragments inclus (#include) : non compiles seuls
    endif()
    file(RELATIVE_PATH rel "${shader_dir}" "${src}")
    set(spv "${out_dir}/${rel}.spv")
    get_filename_component(spv_dir "${spv}" DIRECTORY)
    file(MAKE_DIRECTORY "${spv_dir}")
    add_custom_command(
      OUTPUT "${spv}"
      COMMAND Vulkan::glslc --target-env=vulkan1.3 -std=460 -O -I "${shader_dir}" -o "${spv}" "${src}"
      DEPENDS "${src}" ${includes}
      COMMENT "glslc ${rel}"
      VERBATIM)
    list(APPEND spv_files "${spv}")
  endforeach()
  add_custom_target(${target}_shaders DEPENDS ${spv_files})
  add_dependencies(${target} ${target}_shaders)
endfunction()
