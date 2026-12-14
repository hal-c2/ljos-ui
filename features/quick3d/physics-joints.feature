# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-physics-physicsjoint.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-physics-fixedjoint.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-physics-revolutejoint.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-physics-prismaticjoint.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-physics-sphericaljoint.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-physics-distancejoint.html
# Not yet verified on Qt: QtQuick3D.Physics is not installed beside qml6 on
# the reference machine. The expectations come from the documentation.

@ljos-only
Feature: Joints hold bodies together
  A joint ties bodyB to bodyA, each at an anchor of its own: positionA and
  orientationA relative to bodyA, positionB and orientationB relative to
  bodyB. A body left unset is the world, so an anchor on it is in the world.
  What the joint lets the anchors do apart is the joint's kind: nothing for
  a FixedJoint, turning about the anchor's x axis for a RevoluteJoint,
  sliding along it for a PrismaticJoint, turning every way for a
  SphericalJoint, and anything within a distance for a DistanceJoint.

  Rule: A joint to the world holds a body up

    Scenario: A FixedJoint keeps a box where it was
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Physics
        Item {
          View3D {
            id: view
            PhysicsWorld { objectName: "world"; scene: view.scene }
            DynamicRigidBody {
              id: box
              objectName: "box"
              y: 200
              collisionShapes: SphereShape {}
            }
            FixedJoint { bodyB: box; positionA: Qt.vector3d(0, 200, 0) }
          }
        }
        """
      When 1 second passes
      Then the property "y" of "box" is within 2 of 200
      And the property "x" of "box" is within 2 of 0

    Scenario: A DistanceJoint lets a box fall as far as its maxDistance
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Physics
        Item {
          View3D {
            id: view
            PhysicsWorld { objectName: "world"; scene: view.scene }
            DynamicRigidBody {
              id: box
              objectName: "box"
              y: 200
              collisionShapes: SphereShape {}
            }
            DistanceJoint {
              objectName: "rope"
              bodyB: box
              positionA: Qt.vector3d(0, 200, 0)
              maxDistance: 50
            }
          }
        }
        """
      When 1 second passes
      Then the property "y" of "box" is within 4 of 150
      When the property "maxDistance" of "rope" is set to 120
      And 1 second passes
      Then the property "y" of "box" is within 4 of 80

    Scenario: A PrismaticJoint stops a sliding box at its lowerLimit
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Physics
        Item {
          View3D {
            id: view
            PhysicsWorld { objectName: "world"; scene: view.scene }
            DynamicRigidBody {
              id: box
              objectName: "box"
              y: 200
              collisionShapes: SphereShape {}
            }
            PrismaticJoint {
              bodyB: box
              positionA: Qt.vector3d(0, 200, 0)
              orientationA: Qt.quaternion(0.70710678, 0, 0, 0.70710678)
              orientationB: Qt.quaternion(0.70710678, 0, 0, 0.70710678)
              lowerLimit: -50
              upperLimit: 50
            }
          }
        }
        """
      When 1 second passes
      Then the property "y" of "box" is within 4 of 150
      And the property "x" of "box" is within 2 of 0

  Rule: A body hung from a point swings but keeps its reach

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Physics
        Item {
          View3D {
            id: view
            PhysicsWorld { objectName: "world"; scene: view.scene }
            DynamicRigidBody {
              id: hinged; objectName: "hinged"; y: 200; z: 100
              property real reach: Math.hypot(x, y - 200, z)
              function push(x, y, z) { setLinearVelocity(Qt.vector3d(x, y, z)) }
              collisionShapes: SphereShape {}
            }
            RevoluteJoint { bodyB: hinged; positionA: Qt.vector3d(0, 200, 0); positionB: Qt.vector3d(0, 0, -100) }
            DynamicRigidBody {
              id: ball; objectName: "ball"; x: 300; y: 200; z: 100
              property real reach: Math.hypot(x - 300, y - 200, z)
              function push(x, y, z) { setLinearVelocity(Qt.vector3d(x, y, z)) }
              collisionShapes: SphereShape {}
            }
            SphericalJoint { bodyB: ball; positionA: Qt.vector3d(300, 200, 0); positionB: Qt.vector3d(0, 0, -100) }
          }
        }
        """

    Scenario: A RevoluteJoint swings about its x axis only
      When the method "push" of "hinged" is called with 80, 0, 0
      And 500 milliseconds pass
      Then the property "y" of "hinged" is at most 190
      And the property "reach" of "hinged" is within 4 of 100
      And the property "x" of "hinged" is within 2 of 0

    Scenario: A SphericalJoint swings every way
      When the method "push" of "ball" is called with 80, 0, 0
      And 500 milliseconds pass
      Then the property "y" of "ball" is at most 190
      And the property "reach" of "ball" is within 4 of 100
      And the property "x" of "ball" is at least 305

  Rule: A SphericalJoint's cone holds each axis to its own angle

    A ball hangs 100 out along the anchor's x axis: falling turns it about z,
    a push along z turns it about y. Each angle is in radians.

    Scenario: A tight coneLimitZ keeps the ball from falling
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Physics
        Item {
          View3D {
            id: view
            PhysicsWorld { objectName: "world"; scene: view.scene }
            DynamicRigidBody {
              id: ball; objectName: "ball"; x: 100; y: 200
              property real reach: Math.hypot(x, y - 200, z)
              collisionShapes: SphereShape {}
            }
            SphericalJoint {
              bodyB: ball
              positionA: Qt.vector3d(0, 200, 0)
              positionB: Qt.vector3d(-100, 0, 0)
              enableConeLimit: true
              coneLimitY: 1.0
              coneLimitZ: 0.1
            }
          }
        }
        """
      When 1 second passes
      Then the property "y" of "ball" is at least 188
      And the property "reach" of "ball" is within 4 of 100

    Scenario: A tight coneLimitY keeps a pushed ball from swinging
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Physics
        Item {
          View3D {
            id: view
            PhysicsWorld { objectName: "world"; scene: view.scene; gravity: Qt.vector3d(0, 0, 0) }
            DynamicRigidBody {
              id: ball; objectName: "ball"; x: 100; y: 200
              property real swing: Math.abs(z)
              property real reach: Math.hypot(x, y - 200, z)
              collisionShapes: SphereShape {}
              function push(x, y, z) { setLinearVelocity(Qt.vector3d(x, y, z)) }
            }
            SphericalJoint {
              bodyB: ball
              positionA: Qt.vector3d(0, 200, 0)
              positionB: Qt.vector3d(-100, 0, 0)
              enableConeLimit: true
              coneLimitY: 0.1
              coneLimitZ: 1.0
            }
          }
        }
        """
      When the method "push" of "ball" is called with 0, 0, 80
      And 1 second passes
      Then the property "swing" of "ball" is at most 12
      And the property "reach" of "ball" is within 4 of 100

  Rule: A joint goes when it or a body of it goes, and comes back with the body

    Scenario: Destroying a joint lets its body fall
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Physics
        Item {
          View3D {
            id: view
            PhysicsWorld { objectName: "world"; scene: view.scene }
            DynamicRigidBody {
              id: box; objectName: "box"; y: 200
              property var joint: null
              function cut() { joint.destroy() }
              collisionShapes: SphereShape {}
            }
          }
          Component { id: made; FixedJoint {} }
          Component.onCompleted: box.joint = made.createObject(view, { bodyB: box, positionA: Qt.vector3d(0, 200, 0) })
        }
        """
      When 1 second passes
      Then the property "y" of "box" is within 2 of 200
      When the method "cut" of "box" is called
      And 1 second passes
      Then the property "y" of "box" is at most 150

    Scenario: A body asleep on a joint falls when what holds it leaves the world
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Physics
        Item {
          View3D {
            id: view
            PhysicsWorld { objectName: "world"; scene: view.scene }
            StaticRigidBody { id: anchor; objectName: "anchor"; y: 200 }
            DynamicRigidBody {
              id: box; objectName: "box"; y: 200
              collisionShapes: SphereShape {}
            }
            FixedJoint { bodyA: anchor; bodyB: box }
          }
        }
        """
      When 5 seconds pass
      And the property "simulationEnabled" of "anchor" is set to false
      And 1 second passes
      Then the property "y" of "box" is at most 150

    Scenario: A body put back into the world is joined again
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Physics
        Item {
          View3D {
            id: view
            PhysicsWorld { objectName: "world"; scene: view.scene }
            DynamicRigidBody {
              id: box; objectName: "box"; y: 200
              collisionShapes: SphereShape {}
            }
            FixedJoint { bodyB: box; positionA: Qt.vector3d(0, 200, 0) }
          }
        }
        """
      When the property "simulationEnabled" of "box" is set to false
      And 100 milliseconds pass
      And the property "simulationEnabled" of "box" is set to true
      And 1 second passes
      Then the property "y" of "box" is within 2 of 200

  Rule: A joint between two bodies moves them together

    Scenario: A FixedJoint carries one body along with the other
      Given the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Physics
        Item {
          View3D {
            id: view
            PhysicsWorld { objectName: "world"; scene: view.scene; gravity: Qt.vector3d(0, 0, 0) }
            DynamicRigidBody {
              id: front
              objectName: "front"
              function push(x, y, z) { applyCentralImpulse(Qt.vector3d(x, y, z)) }
              collisionShapes: SphereShape {}
            }
            DynamicRigidBody {
              id: back
              objectName: "back"
              x: -150
              property real gap: front.x - x
              collisionShapes: SphereShape {}
            }
            FixedJoint { bodyA: front; bodyB: back; positionA: Qt.vector3d(-150, 0, 0) }
          }
        }
        """
      When the method "push" of "front" is called with 100000, 0, 0
      And 1 second passes
      Then the property "x" of "front" is at least 20
      And the property "gap" of "back" is within 3 of 150
