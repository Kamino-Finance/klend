use anchor_lang::{
    prelude::*,
    solana_program::{
        instruction::{get_stack_height, Instruction, TRANSACTION_LEVEL_STACK_HEIGHT},
        system_program,
    },
    Result,
};
use solana_program::sysvar::instructions::{
    load_current_index_checked, load_instruction_at_checked,
};

use crate::{
    state::LendingMarket,
    utils::{CPI_WHITELISTED_ACCOUNTS, RESTRICTED_PROGRAMS},
    LendingError,
};



const ADVANCE_NONCE_ACCOUNT_IX_DISCM: [u8; 4] = 4u32.to_le_bytes();


pub trait InstructionLoader {
    fn load_instruction_at(&self, index: usize) -> std::result::Result<Instruction, ProgramError>;

    fn load_current_index(&self) -> std::result::Result<u16, ProgramError>;

    fn is_flash_forbidden_cpi_call(&self) -> Result<bool> {
       
       
       
       
       
       
       
       
       

        let current_index = self.load_current_index()? as usize;
        let current_ixn = self.load_instruction_at(current_index)?;

       
       
        if crate::ID != current_ixn.program_id {
            return Ok(true);
        }

        if get_stack_height() > TRANSACTION_LEVEL_STACK_HEIGHT {
            return Ok(true);
        }
        Ok(false)
    }

    fn is_forbidden_cpi_call(&self) -> Result<bool> {
       
       
       
       
       
       
       
       
       
        let current_index = self.load_current_index()? as usize;
        let current_ixn = self.load_instruction_at(current_index)?;

       
       
        if crate::ID != current_ixn.program_id {
            let whitelisted_account = CPI_WHITELISTED_ACCOUNTS
                .iter()
                .find(|account| account.program_id == current_ixn.program_id);

            match whitelisted_account {
                Some(whitelisted_account) => {
                   
                    if get_stack_height()
                        > (TRANSACTION_LEVEL_STACK_HEIGHT + whitelisted_account.whitelist_level)
                    {
                        Ok(true)
                    } else {
                        Ok(false)
                    }
                }
               
                None => Ok(true),
            }
        } else if get_stack_height() > TRANSACTION_LEVEL_STACK_HEIGHT {
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn tx_includes_restricted_programs(&self) -> Result<bool> {
        let ix_iterator = IxIterator::new_at(0, self);

        for ix_result in ix_iterator {
            let ix = ix_result?;
            if RESTRICTED_PROGRAMS.contains(&ix.program_id) {
                return Ok(true);
            }
        }

        Ok(false)
    }

    fn tx_includes_advance_nonce_ix(&self) -> Result<bool> {
        let ix_iterator = IxIterator::new_at(0, self);

        for ix_result in ix_iterator {
            let ix = ix_result?;
            if ix.program_id == system_program::ID
                && ix.data.len() >= 4
                && ix.data[..4] == ADVANCE_NONCE_ACCOUNT_IX_DISCM
            {
                return Ok(true);
            }
        }

        Ok(false)
    }
}

pub struct BpfInstructionLoader<'a, 'info> {
    pub instruction_sysvar_account_info: &'a AccountInfo<'info>,
}

impl BpfInstructionLoader<'_, '_> {
    pub fn new<'a, 'info>(
        instruction_sysvar_account_info: &'a AccountInfo<'info>,
    ) -> BpfInstructionLoader<'a, 'info> {
        BpfInstructionLoader {
            instruction_sysvar_account_info,
        }
    }
}

impl<'a, 'info> InstructionLoader for BpfInstructionLoader<'a, 'info> {
    fn load_instruction_at(&self, index: usize) -> std::result::Result<Instruction, ProgramError> {
        load_instruction_at_checked(index, self.instruction_sysvar_account_info)
    }

    fn load_current_index(&self) -> std::result::Result<u16, ProgramError> {
        load_current_index_checked(self.instruction_sysvar_account_info)
    }
}

pub struct IxIterator<'a, IxLoader: InstructionLoader + ?Sized> {
    current_ix_index: usize,
    instruction_loader: &'a IxLoader,
}

impl<'a, IxLoader: ?Sized> IxIterator<'a, IxLoader>
where
    IxLoader: InstructionLoader,
{
    pub fn new_at(start_ix_index: usize, instruction_loader: &'a IxLoader) -> Self {
        Self {
            current_ix_index: start_ix_index,
            instruction_loader,
        }
    }
}

impl<IxLoader: ?Sized> Iterator for IxIterator<'_, IxLoader>
where
    IxLoader: InstructionLoader,
{
    type Item = std::result::Result<Instruction, ProgramError>;

    fn next(&mut self) -> Option<Self::Item> {
        match self
            .instruction_loader
            .load_instruction_at(self.current_ix_index)
        {
            Ok(ix) => {
                self.current_ix_index = self.current_ix_index.checked_add(1).unwrap();
                Some(Ok(ix))
            }
            Err(ProgramError::InvalidArgument) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

pub fn no_restricted_programs_within_tx(
    instruction_sysvar_account_info: &AccountInfo,
) -> Result<bool> {
    let instruction_loader = BpfInstructionLoader::new(instruction_sysvar_account_info);
    Ok(!instruction_loader.tx_includes_restricted_programs()?)
}

pub fn check_no_advance_nonce_ix_within_tx(
    instruction_sysvar_account_info: &AccountInfo,
) -> Result<()> {
    let instruction_loader = BpfInstructionLoader::new(instruction_sysvar_account_info);
    require!(
        !instruction_loader.tx_includes_advance_nonce_ix()?,
        LendingError::TransactionIncludesNonceInstruction
    );
    Ok(())
}





pub fn check_advance_nonce_presence_if_needed(
    market: &LendingMarket,
    instruction_sysvar_account_info: &AccountInfo,
) -> Result<()> {
    if market.is_nonce_block_disabled() {
        return Ok(());
    }
    check_no_advance_nonce_ix_within_tx(instruction_sysvar_account_info)
}

