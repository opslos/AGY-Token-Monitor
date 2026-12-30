// swift-tools-version: 6.0

import PackageDescription

let package = Package(
    name: "AgyTokenMonitor",
    platforms: [
        .macOS(.v14)
    ],
    products: [
        .executable(name: "AgyTokenMonitor", targets: ["AgyTokenMonitor"])
    ],
    targets: [
        .target(
            name: "AgyTokenMonitorCore",
            linkerSettings: [
                .linkedLibrary("sqlite3")
            ]
        ),
        .executableTarget(
            name: "AgyTokenMonitor",
            dependencies: ["AgyTokenMonitorCore"]
        ),
        .testTarget(
            name: "AgyTokenMonitorTests",
            dependencies: ["AgyTokenMonitorCore"]
        )
    ]
)
