use glow::HasContext;

use crate::AppResult;

fn compile_shader(gl: &glow::Context, shader_type: u32, source: &str) -> AppResult<glow::Shader> {
    unsafe {
        let shader = gl.create_shader(shader_type)?;

        gl.shader_source(shader, source);
        gl.compile_shader(shader);

        if !gl.get_shader_compile_status(shader) {
            let log = gl.get_shader_info_log(shader);

            gl.delete_shader(shader);

            return Err(format!("Shader compilation failed: {log}").into());
        }

        Ok(shader)
    }
}

pub(crate) fn create_program(
    gl: &glow::Context,
    vertex_source: &str,
    fragment_source: &str,
) -> AppResult<glow::Program> {
    let vertex = compile_shader(gl, glow::VERTEX_SHADER, vertex_source)?;

    let fragment = match compile_shader(gl, glow::FRAGMENT_SHADER, fragment_source) {
        Ok(shader) => shader,

        Err(error) => {
            unsafe {
                gl.delete_shader(vertex);
            }

            return Err(error);
        }
    };

    unsafe {
        let program = match gl.create_program() {
            Ok(program) => program,

            Err(error) => {
                gl.delete_shader(vertex);
                gl.delete_shader(fragment);

                return Err(error.into());
            }
        };

        gl.attach_shader(program, vertex);
        gl.attach_shader(program, fragment);

        gl.link_program(program);

        let success = gl.get_program_link_status(program);

        let log = gl.get_program_info_log(program);

        gl.detach_shader(program, vertex);
        gl.detach_shader(program, fragment);

        gl.delete_shader(vertex);
        gl.delete_shader(fragment);

        if !success {
            gl.delete_program(program);

            return Err(format!("Program linking failed: {log}").into());
        }

        Ok(program)
    }
}
