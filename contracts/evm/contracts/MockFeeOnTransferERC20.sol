// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

/// @title MockFeeOnTransferERC20
/// @notice Token ERC-20 con comisión por transferencia usado EXCLUSIVAMENTE en pruebas de rechazo
///         de tokens fee-on-transfer en CambalacheHTLC (CONT-HTLC-001).
contract MockFeeOnTransferERC20 {
    string public name = "FeeToken";
    string public symbol = "FEE";
    uint8 public constant decimals = 18;
    uint256 public totalSupply;
    uint256 public immutable feeBps; // p. ej. 100 = 1%

    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;

    event Transfer(address indexed from, address indexed to, uint256 value);
    event Approval(address indexed owner, address indexed spender, uint256 value);

    constructor(uint256 feeBps_) {
        require(feeBps_ > 0 && feeBps_ < 10_000, "invalid feeBps");
        feeBps = feeBps_;
    }

    function mint(address to, uint256 amount) external {
        totalSupply += amount;
        balanceOf[to] += amount;
        emit Transfer(address(0), to, amount);
    }

    function approve(address spender, uint256 amount) external returns (bool) {
        allowance[msg.sender][spender] = amount;
        emit Approval(msg.sender, spender, amount);
        return true;
    }

    function transfer(address to, uint256 amount) external returns (bool) {
        return _transferWithFee(msg.sender, to, amount);
    }

    function transferFrom(address from, address to, uint256 amount) external returns (bool) {
        uint256 allowed = allowance[from][msg.sender];
        require(allowed >= amount, "allowance");
        allowance[from][msg.sender] = allowed - amount;
        return _transferWithFee(from, to, amount);
    }

    function _transferWithFee(address from, address to, uint256 amount) internal returns (bool) {
        require(balanceOf[from] >= amount, "balance");
        uint256 fee = (amount * feeBps) / 10_000;
        if (fee == 0 && amount > 0) {
            fee = 1;
        }
        uint256 net = amount - fee;
        balanceOf[from] -= amount;
        balanceOf[to] += net;
        totalSupply -= fee;
        emit Transfer(from, to, net);
        emit Transfer(from, address(0), fee);
        return true;
    }
}
