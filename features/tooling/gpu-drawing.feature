# Sources:
#   docs/ARCHITECTURE.md (section 7.1: the painters, and the window drawn on the processor)
#   docs/research/17-size-tiers.md (section 2.2: what draws in each tier)
#   docs/research/14-tree-shaking.md (a build carries only what its files reach)
#   https://doc.qt.io/qt-6/qml-qtquick-shadereffect.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-view3d.html
# `mise run bundle` and what a program is built to draw with are Ljós's own: Qt's scene graph always
# carries every backend it was built with.

@ljos-only @headless
Feature: A program carries only what it draws with
  A window is drawn with GL, with wgpu or on the processor. On Linux GL
  draws, so a program there is built with GL and the processor's drawing
  alone: where GL cannot be had, the processor draws its windows, and
  the log says so. wgpu is large, and is built in where something needs
  it: a program with 3D views, one its users change, or one that asks
  for it (`--with wgpu`), which then draws with it where GL cannot be
  had.

  `--no-gpu` leaves GL out too: the program is drawn on the processor
  alone, for a machine that has no GPU. What only a GPU can draw, a
  ShaderEffect's own program or a 3D view, is then refused at the line
  it is written on, before anything is built. A window that can be seen
  through is drawn over black there. The program works all the same, so
  it is built, and its author warned.

  Background:
    # The author runs the task without mise, from the scenario's directory;
    # the `mise run` this suite runs under must not say they were elsewhere.
    Given the author's environment has no "MISE_ORIGINAL_CWD"

  Rule: wgpu is built in only where something needs it

    Scenario: A program without 3D is built without wgpu
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 10
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu"
      Then the command exits with status 0
      And the command's output mentions "draws with GL, and on the processor where GL cannot be had (--with wgpu draws with wgpu there)"
      And the command's output mentions "--features gl,x11,title-bar "
      And the command's output does not mention "needs the GPU"

    Scenario: A program with a 3D view carries wgpu
      Given the file "Main.qml":
        """qml
        import QtQuick3D
        View3D {
          width: 10
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu"
      Then the command exits with status 0
      And the command's output mentions "needs the GPU: Main.qml:2:1: View3D"
      And the command's output mentions "draws with GL, and with wgpu, which 3D views need"
      And the command's output mentions "--features quick3d"

    Scenario: The author keeps wgpu for a machine whose GL cannot be had
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 10
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --with wgpu"
      Then the command exits with status 0
      And the command's output mentions "draws with GL, and with wgpu where GL cannot be had (--with wgpu)"
      And the command's output mentions "--features wgpu"

    Scenario: A program its users change carries wgpu
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 10
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --with user-qml"
      Then the command exits with status 0
      And the command's output mentions "draws with GL, and with wgpu where GL cannot be had: a program its users change, or one the inspector looks at, may be given QML that needs the GPU"
      And the command's output mentions "--features user-qml,"
      And the command's output mentions ",wgpu "

    Scenario: The author is told which line the processor leaves out where GL cannot be had
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          ShaderEffect { width: 10; height: 10 }
          ShaderEffect { width: 20; height: 20 }
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu"
      Then the command exits with status 0
      And the command's output mentions "needs the GPU: Main.qml:3:3: ShaderEffect (and 1 more place)"
      And the command's output mentions "draws with GL, and on the processor where GL cannot be had"

    # Only Linux's windows are drawn with GL.
    Scenario: A program for a phone is drawn with wgpu
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 10
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target aarch64-linux-android"
      Then the command exits with status 0
      And the command's output mentions "draws with wgpu, as every program for aarch64-linux-android does"

  Rule: --no-gpu builds a program the processor draws

    Scenario: A program is built for a machine with no GPU
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 10
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --no-gpu"
      Then the command exits with status 0
      And the command's output mentions "draws on the processor alone (--no-gpu)"
      And the command's output mentions "--no-default-features"
      And the command's output mentions "--features x11,title-bar "

    Scenario: A program drawn on the processor keeps the JS engine it needs
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          visible: /^a+$/.test("aaa")
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --no-gpu"
      Then the command exits with status 0
      And the command's output mentions "needs the JS engine: Main.qml:3:"
      And the command's output mentions "--features js,x11,title-bar "
      And the command's output mentions "--no-default-features"

    Scenario Outline: What only a GPU can draw is refused where it is written: <type>
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        Item {
          <type> {
            width: 10
          }
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --no-gpu"
      Then the command exits with status 1
      And the command's output mentions "needs the GPU: Main.qml:4:3: <type>"
      And the command's output mentions "--no-gpu draws on the processor alone, which cannot draw it"

      Examples:
        | type         |
        | ShaderEffect |
        | View3D       |

    # A `.ljos` file imports a shader as a type, so the shader's name says what the line is.
    Scenario: A shader file is refused where the author places it
      Given the file "tint.frag":
        """
        #version 440
        layout(location = 0) out vec4 fragColor;
        void main() { fragColor = vec4(1.0); }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "tint.frag" as Tint
        Item {
          Tint { width: 10 }
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --no-gpu"
      Then the command exits with status 1
      And the command's output mentions "needs the GPU: Main.ljos:4:3: tint.frag"
      And the command's output mentions "--no-gpu draws on the processor alone, which cannot draw it"

    Scenario Outline: What a script makes by its name is refused in the script: <script>
      Given the file "<script>":
        """
        <declared> {
          return Qt.createComponent("QtQuick", "ShaderEffect")
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import "<script>" as Glow
        Item {
          Component.onCompleted: Glow.glow()
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --no-gpu"
      Then the command exits with status 1
      And the command's output mentions "needs the GPU: <script>:2: ShaderEffect"
      And the command's output mentions "--no-gpu draws on the processor alone, which cannot draw it"

      Examples:
        | script   | declared                        |
        | glow.js  | function glow()                 |
        | glow.mjs | export function glow()          |
        | glow.ts  | export function glow()          |
        | glow.lts | export function glow(): unknown |

    Scenario Outline: A window that can be seen through is built, with a warning: <colour>
      Given the file "Main.qml":
        """qml
        import QtQuick
        Window {
          color: <colour>
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --no-gpu"
      Then the command exits with status 0
      And the command's output mentions "WARNING: can be seen through: Main.qml:2:1: Window: --no-gpu draws on the processor alone, which draws the window over black"
      And the command's output mentions "draws on the processor alone (--no-gpu)"

      Examples:
        | colour                |
        | "transparent"         |
        | "#80ffffff"           |
        | Qt.rgba(0, 0, 0, 0.5) |

    Scenario: A window that hides what is behind it is not warned of
      Given the file "Main.qml":
        """qml
        import QtQuick
        Window {
          color: "white"
          Rectangle { color: "transparent" }
        }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --no-gpu"
      Then the command exits with status 0
      And the command's output does not mention "WARNING"

    Scenario Outline: The GPU is left out and asked for at once by <option>
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { }
        """
      When the author runs "mise-tasks/bundle . --dry --target x86_64-unknown-linux-gnu --no-gpu <option>"
      Then the command exits with status 1
      And the command's output mentions "--no-gpu draws on the processor alone, and <option> needs the GPU: one or the other"

      Examples:
        | option         |
        | --3d           |
        | --with physics |
        | --with wgpu    |
        | --with gl      |

    Scenario: A phone's program is always drawn on its GPU
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { }
        """
      When the author runs "mise-tasks/bundle . --dry --target aarch64-linux-android --no-gpu"
      Then the command exits with status 1
      And the command's output mentions "--no-gpu is for Linux: a program for aarch64-linux-android is always drawn with wgpu"

    Scenario: The machine cargo's settings name is the one a program is built for
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "cargo-home/config.toml":
        """toml
        [build]
        target = "aarch64-linux-android"
        """
      And the author's environment has "CARGO_HOME" set to "{project}/cargo-home"
      And the author's environment has no "CARGO_BUILD_TARGET"
      When the author runs "mise-tasks/bundle . --dry --no-gpu"
      Then the command exits with status 1
      And the command's output mentions "--no-gpu is for Linux: a program for aarch64-linux-android is always drawn with wgpu"
      When the author runs "mise-tasks/bundle . --dry --no-gpu --target x86_64-unknown-linux-gnu"
      Then the command exits with status 0

    Scenario: Settings that name two machines leave it to --target
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "cargo-home/config.toml":
        """toml
        [build]
        target = ["x86_64-unknown-linux-gnu", "aarch64-linux-android"]
        """
      And the author's environment has "CARGO_HOME" set to "{project}/cargo-home"
      And the author's environment has no "CARGO_BUILD_TARGET"
      When the author runs "mise-tasks/bundle . --dry --no-gpu"
      Then the command exits with status 1
      And the command's output mentions "name it with --target"

  Rule: The report of what a program reaches names what needs the GPU

    Scenario: A file nothing reaches needs nothing
      Given the file "Glow.qml":
        """qml
        import QtQuick
        ShaderEffect { }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Item { }
        """
      When the author runs "ljos check . --reaches"
      Then the command exits with status 0
      And the command's output does not mention "needs the GPU"

    Scenario: A component's ShaderEffect is named in the component's file
      Given the file "Glow.qml":
        """qml
        import QtQuick
        ShaderEffect { }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Glow { width: 10 }
        }
        """
      When the author runs "ljos check . --reaches"
      Then the command exits with status 0
      And the command's output mentions "needs the GPU: Glow.qml:2:1: ShaderEffect"

    Scenario: A window that can be seen through is named where it is made
      Given the file "Glass.qml":
        """qml
        import QtQuick
        Window { color: "transparent" }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Glass { }
        }
        """
      When the author runs "ljos check . --reaches"
      Then the command exits with status 0
      And the command's output mentions "can be seen through: Glass.qml:2:1: Window"
      And the command's output does not mention "needs the GPU"
