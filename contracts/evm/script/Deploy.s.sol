// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {ScriptBase, Console} from "./ScriptBase.sol";
import {CambalacheHTLC} from "../contracts/CambalacheHTLC.sol";
import {MockERC20} from "../contracts/MockERC20.sol";

/// @title DeployScript
/// @notice Despliega CambalacheHTLC (inmutable, sin custodia) y opcionalmente MockERC20 solo en cadenas locales.
/// @dev Uso con Anvil (pasando --private-key o --unlocked desde CLI, sin incrustar secretos en código):
///      forge script script/Deploy.s.sol:DeployScript --rpc-url http://127.0.0.1:8545 --broadcast
contract DeployScript is ScriptBase {
    function run() external returns (CambalacheHTLC htlc, MockERC20 mockToken) {
        bool deployMock = vm.envOr("DEPLOY_MOCK_ERC20", block.chainid == 31337);
        address mintTo = vm.envOr("MOCK_MINT_TO", address(0));
        uint256 mintAmount = vm.envOr("MOCK_MINT_AMOUNT", uint256(10_000e6));

        vm.startBroadcast();

        htlc = new CambalacheHTLC();
        Console.log("CambalacheHTLC desplegado en:", address(htlc));

        if (deployMock) {
            require(block.chainid == 31337, "MockERC20 solo debe desplegarse en cadenas locales");
            mockToken = new MockERC20("TestUSDC", "tUSDC", 6);
            Console.log("MockERC20 (TestUSDC) desplegado en:", address(mockToken));

            if (mintTo != address(0) && mintAmount > 0) {
                mockToken.mint(mintTo, mintAmount);
                Console.log("MockERC20 minteado a:", mintTo);
                Console.log("MockERC20 monto (unidades minimas):", mintAmount);
            }
        }

        vm.stopBroadcast();
    }
}
